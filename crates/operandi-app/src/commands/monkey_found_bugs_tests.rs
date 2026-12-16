//! Bugs the monkey sessions found (Windows test run of 2026-12-15,
//! upstream main `998d4d098`, seeds 1053, 1984, 2661, 2838), cut down to
//! their shortest steps by `monkey_replay_tests.rs`. Both were fixed in
//! #1517 and #1518; these keep the monkey's own steps passing.
use crate::command_contract_tests::Setup;
use operandi_core::persistence;

/// The scene saves, and reopens to the same bytes.
fn saves_and_reopens_the_same(a: &crate::Operandi, after: &str) {
    let bytes = persistence::encode(&a.editor.scene)
        .unwrap_or_else(|e| panic!("after {after}: can't save: {e}"));
    let again = persistence::encode(&persistence::decode(&bytes).expect("reopens"))
        .expect("the reopened scene saves");
    assert!(
        again == bytes,
        "after {after}: saves and reopens differently"
    );
}

/// Monkey seeds 2661 and 2838: a script command that replaces a mesh
/// wholesale (Set Mesh Data with polygons, Set Point Cloud) left the
/// item's locked and hidden sets numbering the old elements, so the scene
/// could not be saved. These commands run their edit straight on the
/// editor and never reach the lock/hide guard (`protect_elements`) that
/// every dispatched command goes through.
#[test]
fn replacing_a_mesh_by_script_leaves_no_lock_or_hide_on_missing_elements() {
    let cases = [
        (
            Setup::Points,
            "lock.unsel",
            "operandi.mesh.setData points:[[0,0,0],[1,0,0],[0,1,0]] polygons:[[0,1,2]]",
        ),
        (
            Setup::Polygons,
            "lock.invert",
            "operandi.cloud.set points:[[0,0,0],[1,0,0]] rotations:[[0,0,0],[0,1.5708,0]] scales:[1,0.5]",
        ),
        (
            Setup::Polygons,
            "hide.unsel",
            "operandi.mesh.setData points:[[0,0,0],[1,0,0],[0,1,0]] polygons:[[0,1,2]]",
        ),
    ];
    for (setup, protect, replace) in cases {
        let mut a = setup.app();
        a.execute(protect);
        a.execute(replace);
        for item in &a.editor.scene.items {
            item.elements.validate(&item.mesh).unwrap_or_else(|e| {
                panic!("{setup:?}, {protect} then {replace}: {:?}: {e}", item.name)
            });
        }
        saves_and_reopens_the_same(&a, replace);
    }
}

/// Monkey seeds 1053 and 1984: an item with a keyed channel, then a
/// character rig command that leaves the scene in Setup. Setup mode is
/// view state and is not saved (`Animation::setup`), so the file holds
/// the item at its setup value while reopening poses it from its keys:
/// the reopened scene shows another pose and saves differently. The keys
/// and setup values themselves are saved, so nothing is lost.
#[test]
fn a_scene_saved_in_rig_setup_reopens_the_same() {
    let cases = [
        (
            Setup::Points,
            [
                "operandi.key.add channel:1:pos.Y frame:6 value:1",
                "operandi.acs.rigAdd height:1.8",
                "operandi.acs.guideMirror from:left",
            ],
        ),
        (
            Setup::Nothing,
            [
                "operandi.acs.rigAdd height:1.8",
                "operandi.key.add channel:1:pos.Y frame:6 value:1",
                "operandi.acs.eyelids",
            ],
        ),
    ];
    for (setup, steps) in cases {
        let mut a = setup.app();
        for step in steps {
            a.execute(step);
            saves_and_reopens_the_same(&a, step);
        }
    }
}
