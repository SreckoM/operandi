//! One isolated work copy and a simulated external checkpoint. The
//! observer cannot name a file, choose a winner or trigger an undo.
use super::*;

struct Offer {
    id: String,
    review: Review,
    micros: u128,
}

struct Stage {
    id: String,
    side: Side,
    proposal: Prepared,
    review_us: u128,
    prepare_us: u128,
}

pub(super) struct Branch {
    dir: PathBuf,
    base: Pair,
    checkpoint: Pair,
    editor: Editor,
    session: Session,
    native: Scene,
    mark: u64,
    id: u64,
    original_x: f64,
    offer: Option<Offer>,
    stage: Option<Stage>,
    accepted: Option<Receipt>,
    cancelled: bool,
    pub(super) offers: u32,
}

fn owners() -> Owners {
    [(Geometry, Operandi), (Uv, Operandi)].into()
}

fn conflict(review: &Review) {
    assert_eq!(review.change(Geometry), Change::BothEdited);
    assert_eq!(review.change(Uv), Change::Edited(Operandi));
    for channel in [Materials, Morphs, Weights] {
        assert_eq!(review.change(channel), Change::Clean);
    }
}

fn name(path: &Path) -> &str {
    path.file_name().unwrap().to_str().unwrap()
}

fn save(dir: &Path, file: &str, scene: &Scene) -> Editor {
    let path = dir.join(file);
    fresh(&path, crate::persistence::encode(scene).unwrap());
    let scene = crate::persistence::load(&path).unwrap();
    Editor {
        next_item_id: scene.next_id,
        scene,
        ..Default::default()
    }
}

impl Branch {
    pub(super) fn new(source: &Editor, original: &Pair, dir: PathBuf) -> Self {
        let mut editor = source.clone();
        let base = original.copy_to(&dir, "Branch", original.raw.clone());
        editor
            .lwo_link(
                "reconnect",
                &base.object,
                Some(&base.shot),
                "geometry",
                false,
            )
            .unwrap();
        let link = Link::selected(&editor.scene).unwrap();
        assert_eq!(link.token, Link::selected(&source.scene).unwrap().token);
        assert_eq!(link.targets, ["10000000:1"]);
        let id = link.ids[0];
        let original_x = editor.scene.item(id).unwrap().mesh.vertices[0].x;

        // Simulate a saved external edit by constructing a third, fresh
        // pair. Never write to either the source or the reconnected base.
        let mut external = editor.scene.clone();
        external.item_mut(id).unwrap().mesh.vertices[0].x += 0.375;
        let bytes = export(&external, &link).unwrap().0;
        let raw = lw_object::merge(&base.raw, &bytes, &["geometry".into()]).unwrap();
        let stem = format!("Branch-checkpoint-{}", identity::unique());
        let checkpoint = base.copy_to(&dir, &stem, raw);
        editor
            .lwo_link(
                "checkpoint",
                &checkpoint.object,
                Some(&checkpoint.shot),
                "geometry",
                false,
            )
            .unwrap();

        let before = editor.scene.clone();
        let mesh = &mut editor.scene.item_mut(id).unwrap().mesh;
        mesh.vertices[0].x += 0.125;
        let corner = &mut mesh.uv_maps.get_mut("UVMap").unwrap()[0][1];
        *corner = Some(corner.unwrap() + DVec2::new(0.25, 0.0));
        editor.record("Generated position and UV edit".into(), before);
        let (mut session, job) = Session::begin_open(&editor, owners()).unwrap();
        let review = run(job);
        conflict(&review);
        let native = editor.scene.clone();
        let mark = editor.history_mark();
        assert!(
            session
                .prepare(review, &[(Geometry, Transfer), (Uv, Transfer)])
                .is_err()
        );
        assert_eq!(editor.scene, native);
        assert_eq!(editor.history_mark(), mark);
        let saved = save(&dir, "Pending.opscene", &native);
        conflict(&Session::open(&saved, owners()).unwrap().1);
        Self {
            dir,
            base,
            checkpoint,
            editor,
            session,
            native,
            mark,
            id,
            original_x,
            offer: None,
            stage: None,
            accepted: None,
            cancelled: false,
            offers: 0,
        }
    }

    pub(super) fn invalidate(&mut self) {
        if self.accepted.is_some() || self.cancelled {
            return;
        }
        self.session.cancel();
        let old = self
            .offer
            .take()
            .map(|o| o.id)
            .or_else(|| self.stage.take().map(|s| s.id));
        if let Some(id) = old {
            report(&self.dir, &format!("expired-{id}"), json!({"review":id}));
        }
    }

    pub(super) fn advance(&mut self, serial: u32, count: u32) {
        if self.accepted.is_some() || self.cancelled {
            return;
        }
        if !self.base.unchanged() || !self.checkpoint.unchanged() {
            self.invalidate();
            self.cancelled = true;
            return;
        }
        if let Some(stage) = self.stage.take() {
            self.publish(stage, serial, count);
        } else if let Some(offer) = self.offer.take() {
            self.decide(offer, serial);
        } else if self.offers < 16 {
            self.review(serial, count);
        } else {
            self.cancelled = true;
        }
    }

    fn review(&mut self, serial: u32, count: u32) {
        let start = Instant::now();
        let review = run(self.session.begin_review(&self.editor).unwrap());
        let micros = start.elapsed().as_micros();
        conflict(&review);
        let id = identity::unique();
        self.offers += 1;
        report(
            &self.dir,
            &format!("offer-{id}"),
            json!({
                "review": id, "serial": serial, "callbacks": count, "revision": self.session.revision(),
                "geometry": "both_edited", "uv": "operandi_only", "automatic_transfer_blocked": true,
                "original_x": self.original_x, "operandi_x": self.original_x + 0.125,
                "generated_checkpoint_x": self.original_x + 0.375, "operandi_u_delta": 0.25,
                "item": "10000000", "layer": 1, "point": 0, "review_us": micros,
                "base_sha256": digest(&self.base.raw), "checkpoint_sha256": digest(&self.checkpoint.raw),
            }),
        );
        self.offer = Some(Offer { id, review, micros });
    }

    fn decide(&mut self, offer: Offer, serial: u32) {
        let answer = self.dir.join(format!("answer-{}.txt", offer.id));
        if !answer.exists() && !answer.is_symlink() {
            self.offer = Some(offer);
            return;
        }
        let bytes = if answer.is_file() && !answer.is_symlink() {
            operandi_files::read_whole(&answer, 64).unwrap_or_default()
        } else {
            Vec::new()
        };
        let choice = |s: &str| format!("{} {s}\n", offer.id).into_bytes();
        let side = if bytes == choice("checkpoint") {
            Layout
        } else if bytes == choice("operandi") {
            Operandi
        } else {
            self.cancelled = true;
            self.session.cancel();
            report(
                &self.dir,
                "cancelled",
                json!({"review": offer.id, "explicit": bytes == choice("cancel")}),
            );
            return;
        };
        assert!(offer.review.is_current());
        let start = Instant::now();
        let job = self
            .session
            .begin_prepare(offer.review, &[(Geometry, Resolve(side)), (Uv, Transfer)])
            .unwrap();
        let proposal = run(job);
        let prepare_us = start.elapsed().as_micros();
        let (object, shot) = proposal.destinations();
        assert_eq!(object.parent(), Some(self.dir.as_path()));
        assert_eq!(shot.unwrap().parent(), Some(self.dir.as_path()));
        assert!(!object.exists() && !shot.unwrap().exists());
        report(
            &self.dir,
            &format!("prepared-{}", offer.id),
            json!({
                "review": offer.id, "serial":serial, "prepare_us":prepare_us,
            }),
        );
        // Require a later, still-current observation before publication.
        self.stage = Some(Stage {
            id: offer.id,
            side,
            proposal,
            review_us: offer.micros,
            prepare_us,
        });
    }

    fn publish(&mut self, stage: Stage, serial: u32, count: u32) {
        let start = Instant::now();
        let receipt = self
            .session
            .commit(&mut self.editor, stage.proposal)
            .unwrap();
        let commit_us = start.elapsed().as_micros();
        assert_eq!(
            receipt.sources,
            [(Geometry, stage.side), (Uv, Operandi)].into()
        );
        assert_eq!(self.editor.steps_since(self.mark), 1);
        let link = Link::selected(&self.editor.scene).unwrap();
        assert_eq!(link.targets, ["10000000:1"]);
        let mesh = &self.editor.scene.item(self.id).unwrap().mesh;
        let x = self.original_x + if stage.side == Layout { 0.375 } else { 0.125 };
        assert!((mesh.vertices[0].x - x).abs() < 1e-6);
        assert_eq!(
            mesh.uv_maps,
            self.native.item(self.id).unwrap().mesh.uv_maps
        );
        let raw = fs::read(&link.object).unwrap();
        assert_eq!(lw_object::inspect(&raw).unwrap(), link.remote);
        for key in ["topology", "materials", "weights", "morphs"] {
            assert_eq!(
                link.remote[key],
                lw_object::inspect(&self.base.raw).unwrap()[key]
            );
        }
        let shot = link.shot.as_ref().unwrap();
        let expected = lw_stage::stage(
            &self.checkpoint.scene,
            &self.checkpoint.object,
            &link.object,
            self.dir.as_path(),
        )
        .unwrap();
        assert_eq!(fs::read(shot).unwrap(), expected);
        let checks = self.verify_history();
        report(
            &self.dir,
            "accepted",
            json!({
                "review":stage.id, "serial":serial, "callbacks":count, "point_x":x,
                "winner": if stage.side == Layout {"checkpoint"} else {"operandi"},
                "revision":receipt.revision, "steps":1, "object":name(&link.object),
                "shot":name(shot), "object_sha256":digest(&raw), "shot_sha256":digest(&expected),
                "review_us":stage.review_us, "prepare_us":stage.prepare_us,
                "commit_us":commit_us, "history":checks,
            }),
        );
        self.accepted = Some(receipt);
    }

    fn verify_history(&self) -> Value {
        // Keep the live test editor's exact receipt available if the
        // observer goes away after acceptance. Exercise real native
        // undo and redo on an editor copy with the same undo history.
        let mut copy = self.editor.clone();
        let (mut session, current) = Session::open(&copy, owners()).unwrap();
        clean(&current);
        let stale = session.scope().unwrap();
        let start = Instant::now();
        copy.dispatch(Command::Undo).unwrap();
        assert_eq!(copy.scene, self.native);
        let undo_us = start.elapsed().as_micros();
        conflict(&session.reconnect(&copy).unwrap());
        assert_eq!(
            session.notify(Notice {
                scope: &stale,
                side: Layout,
                sequence: 1,
                channel: None,
                receipt: None
            }),
            Delivery::WrongSession
        );
        copy.dispatch(Command::Redo).unwrap();
        assert_eq!(copy.scene, self.editor.scene);
        clean(&session.reconnect(&copy).unwrap());
        let start = Instant::now();
        let reopened = save(&self.dir, "Accepted.opscene", &copy.scene);
        clean(&Session::open(&reopened, owners()).unwrap().1);
        assert!(Link::selected(&reopened.scene).unwrap() == Link::selected(&copy.scene).unwrap());
        json!({"undo_us":undo_us, "save_reopen_us":start.elapsed().as_micros(),
            "undo_conflict":true, "redo_clean":true, "reopen_clean":true, "stale_rejected":true})
    }

    pub(super) fn close(&mut self, successful: bool) -> &'static str {
        self.invalidate();
        self.session.disconnect();
        if let Some(receipt) = &self.accepted {
            if successful && self.base.unchanged() && self.checkpoint.unchanged() {
                return "accepted";
            }
            self.session.rollback(&mut self.editor, receipt).unwrap();
            assert_eq!(self.editor.scene, self.native);
            let reopened = save(&self.dir, "Recovered.opscene", &self.editor.scene);
            if self.checkpoint.unchanged() {
                conflict(&Session::open(&reopened, owners()).unwrap().1);
            }
            return "rolled_back";
        }
        assert_eq!(self.editor.scene, self.native);
        assert_eq!(self.editor.history_mark(), self.mark);
        assert!(!self.dir.join("Accepted.opscene").exists());
        if self.cancelled {
            "cancelled"
        } else {
            "unreviewed"
        }
    }
}
