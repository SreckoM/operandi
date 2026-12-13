// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// Rendering a stage with a Hydra render delegate (Storm unless the request
// names another), headless: UsdImagingGLEngine on the platform's own
// graphics API (Metal on the Mac, through Hgi), with presentation off,
// reading the AOVs back to the CPU. No window and no OpenGL context are
// needed.
//
// Besides the colour picture it reads the AOVs that feed Operandi's
// outputs where the delegate makes them: depth (made into distance along
// the camera's view axis), Neye (made into a world-space normal),
// primvars:st (the UV) and primId / instanceId (decoded into each mesh's
// Segment colour). Storm has no albedo AOV: the Albedo output is the
// stage drawn once more, unlit, with each surface's base colour as its
// emission (`render_albedo`).
#include "helper.h"

#include <chrono>

#include <pxr/base/gf/camera.h>
#include <pxr/base/gf/frustum.h>
#include <pxr/base/gf/half.h>
#include <pxr/base/gf/range3d.h>
#include <pxr/base/tf/stringUtils.h>
#include <pxr/imaging/cameraUtil/framing.h>
#include <pxr/imaging/glf/simpleLight.h>
#include <pxr/imaging/glf/simpleMaterial.h>
#include <pxr/imaging/hd/aov.h>
#include <pxr/imaging/hd/driver.h>
#include <pxr/imaging/hd/renderBuffer.h>
#include <pxr/imaging/hd/types.h>
#include <pxr/imaging/hdx/taskControllerSceneIndex.h>
#include <pxr/imaging/hdx/tokens.h>
#include <pxr/imaging/hgi/hgi.h>
#include <pxr/imaging/hgi/tokens.h>
#include <pxr/usd/usdGeom/bboxCache.h>
#include <pxr/usd/usdGeom/camera.h>
#include <pxr/usd/usdGeom/metrics.h>
#include <pxr/usd/usdGeom/tokens.h>
#include <pxr/usd/usdLux/lightAPI.h>
#include <pxr/usd/usdShade/connectableAPI.h>
#include <pxr/usd/usdShade/material.h>
#include <pxr/usd/usdShade/shader.h>
#include <pxr/usdImaging/usdImagingGL/engine.h>

#include <algorithm>
#include <cmath>
#include <cstring>
#include <set>

PXR_NAMESPACE_USING_DIRECTIVE

namespace operandi_hydra {

namespace {

bool stage_has_lights(const UsdStageRefPtr& stage) {
    for (const UsdPrim& prim : stage->Traverse()) {
        if (prim.HasAPI<UsdLuxLightAPI>()) return true;
    }
    return false;
}

// A camera looking at the whole stage from above and to the side, for
// `usd` files that have no camera.
void frame_stage(const RenderRequest& r, GfMatrix4d* view, GfMatrix4d* projection) {
    UsdGeomBBoxCache cache(r.time, {UsdGeomTokens->default_, UsdGeomTokens->render});
    GfRange3d box = cache.ComputeWorldBound(r.stage->GetPseudoRoot()).ComputeAlignedRange();
    if (box.IsEmpty()) box = GfRange3d(GfVec3d(-1), GfVec3d(1));
    const GfVec3d centre = box.GetMidpoint();
    const double radius = std::max(box.GetSize().GetLength() * 0.5, 1e-3);
    const bool z_up = UsdGeomGetStageUpAxis(r.stage) == UsdGeomTokens->z;
    const GfVec3d up = z_up ? GfVec3d(0, 0, 1) : GfVec3d(0, 1, 0);
    const GfVec3d toward = z_up ? GfVec3d(1.0, -1.4, 0.8) : GfVec3d(1.0, 0.8, 1.4);
    const double fov = 40.0;
    const double distance = radius / std::sin(fov * 0.5 * M_PI / 180.0);
    GfFrustum frustum;
    frustum.SetPerspective(fov, double(r.width) / double(r.height), distance * 0.01,
                           distance * 4.0);
    *view = GfMatrix4d().SetLookAt(centre + toward.GetNormalized() * distance, centre, up);
    *projection = frustum.ComputeProjectionMatrix();
}

float component(const uint8_t* data, HdFormat component_format, size_t index) {
    switch (component_format) {
        case HdFormatFloat32: return reinterpret_cast<const float*>(data)[index];
        case HdFormatFloat16: return float(reinterpret_cast<const GfHalf*>(data)[index]);
        case HdFormatUNorm8: return data[index] / 255.0f;
        case HdFormatSNorm8:
            return std::max(-1.0f, reinterpret_cast<const int8_t*>(data)[index] / 127.0f);
        case HdFormatInt32: return float(reinterpret_cast<const int32_t*>(data)[index]);
        default: return 0.0f;
    }
}

// An AOV read back: `components` values per pixel, top row first.
struct Buffer {
    int width = 0;
    int height = 0;
    size_t components = 0;
    std::vector<float> values;
    // Int32 buffers (ids) keep their exact integers here.
    std::vector<int32_t> ints;
};

bool read_buffer(UsdImagingGLEngine& engine, const TfToken& aov, Buffer* out) {
    HdRenderBuffer* buffer = engine.GetAovRenderBuffer(aov);
    if (!buffer) return false;
    buffer->Resolve();
    const HdFormat format = buffer->GetFormat();
    const HdFormat component_format = HdGetComponentFormat(format);
    out->components = HdGetComponentCount(format);
    out->width = int(buffer->GetWidth());
    out->height = int(buffer->GetHeight());
    const auto* data = static_cast<const uint8_t*>(buffer->Map());
    if (!data || out->width <= 0 || out->height <= 0 || out->components == 0) {
        if (data) buffer->Unmap();
        return false;
    }
    const size_t row = size_t(out->width) * out->components;
    const bool ints = component_format == HdFormatInt32;
    if (ints) out->ints.resize(row * out->height);
    out->values.resize(row * out->height);
    // Hydra's buffers start at the bottom row; pictures start at the top.
    for (int y = 0; y < out->height; ++y) {
        const size_t src_row = size_t(out->height - 1 - y) * row;
        const size_t dst_row = size_t(y) * row;
        for (size_t i = 0; i < row; ++i) {
            out->values[dst_row + i] = component(data, component_format, src_row + i);
            if (ints) out->ints[dst_row + i] = reinterpret_cast<const int32_t*>(data)[src_row + i];
        }
    }
    buffer->Unmap();
    return true;
}

Picture blank(int width, int height) {
    Picture p;
    p.width = width;
    p.height = height;
    p.rgba.assign(size_t(width) * height * 4, 0.0f);
    return p;
}

// The colour AOV as an RGBA picture (alpha 1 where the buffer has none).
Picture colour_picture(const Buffer& colour) {
    Picture c = blank(colour.width, colour.height);
    const size_t pixels = size_t(c.width) * c.height;
    for (size_t p = 0; p < pixels; ++p) {
        for (size_t k = 0; k < 4; ++k) {
            c.rgba[p * 4 + k] = k < colour.components ? colour.values[p * colour.components + k] : 1.0f;
        }
    }
    return c;
}

// A request's setting as the type the delegate declares for it.
bool typed_setting(const UsdImagingGLRendererSetting& s, const VtValue& v, VtValue* out) {
    double number = 0.0;
    const bool is_number = v.IsHolding<double>() || v.IsHolding<int>() || v.IsHolding<bool>();
    if (v.IsHolding<double>()) number = v.UncheckedGet<double>();
    if (v.IsHolding<int>()) number = v.UncheckedGet<int>();
    if (v.IsHolding<bool>()) number = v.UncheckedGet<bool>() ? 1.0 : 0.0;
    switch (s.type) {
        case UsdImagingGLRendererSetting::TYPE_FLAG:
            if (!is_number) return false;
            *out = VtValue(number != 0.0);
            return true;
        case UsdImagingGLRendererSetting::TYPE_INT:
            if (!is_number) return false;
            *out = VtValue(int(std::lround(number)));
            return true;
        case UsdImagingGLRendererSetting::TYPE_FLOAT:
            if (!is_number) return false;
            *out = VtValue(float(number));
            return true;
        case UsdImagingGLRendererSetting::TYPE_STRING:
            if (!v.IsHolding<std::string>()) return false;
            *out = v;
            return true;
    }
    return false;
}

// The AOV each ORS output name reads.
TfToken aov_for(const std::string& output) {
    if (output == "depth") return HdAovTokens->depth;
    if (output == "normal") return HdAovTokens->Neye;
    if (output == "uv") return HdAovTokensMakePrimvar(TfToken("st"));
    if (output == "segment") return HdAovTokens->primId;
    return TfToken();
}

// UsdImagingGLEngine with its task controller's shadow switch reachable:
// the engine has no public call for it, but keeps the controller in a
// protected member for subclasses (OpenUSD 26.08).
class ShadowEngine : public UsdImagingGLEngine {
public:
    using UsdImagingGLEngine::UsdImagingGLEngine;
    bool enable_shadows(bool on) {
        if (!_taskControllerSceneIndex) return false;
        _taskControllerSceneIndex->SetEnableShadows(on);
        return true;
    }
    // Draw every output single-sampled from now on (Metal won't mix
    // sample counts in one pass). Storm's outputs are multisampled, and
    // on Metal its integer id outputs (primId, instanceId) don't resolve:
    // the picture read back holds stale GPU memory around (and now and
    // then over) what was drawn, never the clear value. Single-sampled
    // ids are exact.
    bool single_sample(const TfTokenVector& aovs) {
        if (!_taskControllerSceneIndex) return false;
        for (const TfToken& aov : aovs) {
            HdAovDescriptor d = _taskControllerSceneIndex->GetRenderOutputSettings(aov);
            if (d.format == HdFormatInvalid || !d.multiSampled) continue;
            d.multiSampled = false;
            _taskControllerSceneIndex->SetRenderOutputSettings(aov, d);
        }
        return true;
    }
};

// The sphere around everything the stage draws.
void stage_bounds(const RenderRequest& r, GfVec3d* centre, double* radius) {
    UsdGeomBBoxCache cache(r.time, {UsdGeomTokens->default_, UsdGeomTokens->render});
    GfRange3d box = cache.ComputeWorldBound(r.stage->GetPseudoRoot()).ComputeAlignedRange();
    if (box.IsEmpty()) box = GfRange3d(GfVec3d(-1), GfVec3d(1));
    *centre = box.GetMidpoint();
    *radius = std::max(box.GetSize().GetLength() * 0.5, 1e-3);
}

// The stage made into its surfaces' base colours: every UsdPreviewSurface
// glows with its diffuse colour (or the image feeding it) and reflects
// nothing, every material draws through that surface, and every light
// (the world's dome included) is turned off. Drawn, that is the albedo.
// Changes `stage` in place: call it after everything else is drawn.
void make_unlit(const UsdStageRefPtr& stage) {
    // UsdPreviewSurface's own diffuseColor when none is authored.
    const GfVec3f preview_default(0.18f);
    std::vector<UsdPrim> lights;
    for (const UsdPrim& prim : stage->Traverse()) {
        if (prim.HasAPI<UsdLuxLightAPI>()) {
            lights.push_back(prim);
            continue;
        }
        if (UsdShadeMaterial(prim)) {
            // Storm prefers the MaterialX network; this leaves it the
            // preview surface edited below.
            prim.RemoveProperty(TfToken("outputs:mtlx:surface"));
            continue;
        }
        UsdShadeShader shader(prim);
        TfToken id;
        if (!shader || !shader.GetShaderId(&id) || id != TfToken("UsdPreviewSurface")) continue;
        UsdShadeInput emissive = shader.CreateInput(TfToken("emissiveColor"), SdfValueTypeNames->Color3f);
        emissive.ClearSources();
        UsdShadeInput diffuse = shader.GetInput(TfToken("diffuseColor"));
        GfVec3f base = preview_default;
        if (diffuse && diffuse.HasConnectedSource()) {
            for (const UsdShadeConnectionSourceInfo& source : diffuse.GetConnectedSources()) {
                emissive.ConnectToSource(source);
            }
            diffuse.ClearSources();
        } else {
            if (diffuse) diffuse.Get(&base);
            emissive.Set(base);
        }
        shader.CreateInput(TfToken("diffuseColor"), SdfValueTypeNames->Color3f).Set(GfVec3f(0.0f));
        // No reflection of any kind.
        shader.CreateInput(TfToken("useSpecularWorkflow"), SdfValueTypeNames->Int).Set(1);
        shader.CreateInput(TfToken("specularColor"), SdfValueTypeNames->Color3f).Set(GfVec3f(0.0f));
        shader.CreateInput(TfToken("metallic"), SdfValueTypeNames->Float).Set(0.0f);
        shader.CreateInput(TfToken("clearcoat"), SdfValueTypeNames->Float).Set(0.0f);
    }
    for (UsdPrim& light : lights) light.SetActive(false);
}

}  // namespace

namespace {

// render_with_hydra without the Albedo output.
bool draw_with_hydra(const RenderRequest& r, RenderResult* out, std::string* error) {
    const TfToken plugin = r.plugin.IsEmpty() ? TfToken("HdStormRendererPlugin") : r.plugin;
    std::string who = UsdImagingGLEngine::GetRendererDisplayName(plugin);
    if (who.empty() || who == "GL") who = "Storm";
    // The Hgi outlives the engine that draws with it.
    HgiUniquePtr hgi = make_hgi(error);
    if (!hgi) return false;
    const bool storm = plugin == TfToken("HdStormRendererPlugin");
    // Storm's shadow maps (shadows.cpp) only on OpenGL and Vulkan: with
    // Metal they don't draw in OpenUSD 26.08, so the Mac keeps them off.
    // Recheck at the next OpenUSD update. OpenGL (Linux) draws them.
    // Path tracers draw shadows themselves.
    const bool metal = hgi->GetAPIName() == HgiTokens->Metal;
    bool storm_shadows = storm && r.shadows && !metal;
    if (storm && r.shadows && metal) {
        out->notes.push_back("Storm can't draw shadows on macOS yet (an OpenUSD limit); use "
                             "Cycles for shadows");
    }
    if (storm_shadows) {
        // The scene index joins Storm's chain when the engine makes its
        // renderer, so it's registered (and told what to cover) first.
        register_shadow_scene_index();
        ShadowOptions shadows;
        shadows.enabled = true;
        shadows.resolution = r.shadow_resolution;
        stage_bounds(r, &shadows.centre, &shadows.radius);
        set_shadow_options(shadows);
    }
    {
        UsdImagingGLEngine::Parameters params;
        params.driver = HdDriver{HgiTokens->renderDriver, VtValue(hgi.get())};
        params.rendererPluginId = plugin;
        params.gpuEnabled = true;
        ShadowEngine engine(params);
        if (engine.GetCurrentRendererId() != plugin) {
            *error = who + " (" + plugin.GetString() +
                     ") didn't load: its plugin description wasn't found, or it can't run here";
            return false;
        }
        engine.SetEnablePresentation(false);
        // The outputs this delegate can make; the rest are left out.
        const TfTokenVector offered = engine.GetRendererAovs();
        auto offers = [&](const TfToken& aov) {
            return std::find(offered.begin(), offered.end(), aov) != offered.end();
        };
        TfTokenVector aovs = {HdAovTokens->color};
        std::vector<std::string> outputs;
        std::vector<std::string> left_out;
        for (const std::string& name : r.outputs) {
            const TfToken aov = aov_for(name);
            if (aov.IsEmpty() || !offers(aov)) {
                left_out.push_back(name);
                continue;
            }
            outputs.push_back(name);
            if (std::find(aovs.begin(), aovs.end(), aov) == aovs.end()) aovs.push_back(aov);
            // instanceId tells copies of one prototype apart (Storm makes
            // it whenever it makes primId).
            if (name == "segment") aovs.push_back(HdAovTokens->instanceId);
        }
        if (!left_out.empty()) {
            out->notes.push_back(who + " doesn't make: " + TfStringJoin(left_out, ", "));
        }
        if (aovs.size() == 1) {
            engine.SetRendererAov(HdAovTokens->color);
        } else {
            engine.SetRendererAovs(aovs);
        }
        engine.SetRenderBufferSize(GfVec2i(r.width, r.height));
        engine.SetFraming(CameraUtilFraming(GfRect2i(GfVec2i(0, 0), r.width, r.height)));
        engine.SetRendererSetting(TfToken("domeLightCameraVisibility"), VtValue(r.dome_visible));
        // 3Delight (HydraNSI) adds a camera headlight to a scene with no
        // lights; Cycles, the source of truth, renders such a scene by
        // its world alone (black without one). Only a `usd` preview asks
        // for a light when the stage has none.
        if (!r.camera_light_if_unlit) {
            engine.SetRendererSetting(TfToken("cameraLightIntensity"), VtValue(0.0f));
        }
        if (storm_shadows && !engine.enable_shadows(true)) {
            storm_shadows = false;
            set_shadow_options(ShadowOptions{});
            out->notes.push_back("Storm's shadow task couldn't be turned on; drawn without shadows");
        }
        if (storm_shadows && r.shadows_beyond_distant) {
            out->notes.push_back("Storm draws shadows only from directional lights");
        }
        // Settings from the Render item, typed as the delegate declares.
        const UsdImagingGLRendererSettingsList declared = engine.GetRendererSettingsList();
        for (const auto& [key, value] : r.settings) {
            auto it = std::find_if(declared.begin(), declared.end(),
                                   [&](const UsdImagingGLRendererSetting& s) {
                                       return s.key.GetString() == key;
                                   });
            VtValue typed;
            if (it == declared.end()) {
                out->notes.push_back(who + " has no setting " + key + "; left out");
            } else if (!typed_setting(*it, value, &typed)) {
                out->notes.push_back(who + ": " + it->name +
                                     " got a value of the wrong kind; left out");
            } else {
                engine.SetRendererSetting(it->key, typed);
            }
        }
        GfMatrix4d view(1.0), projection(1.0);
        if (!r.camera.IsEmpty()) {
            engine.SetCameraPath(r.camera);
            const GfCamera camera =
                UsdGeomCamera(r.stage->GetPrimAtPath(r.camera)).GetCamera(r.time);
            const GfFrustum frustum = camera.GetFrustum();
            view = frustum.ComputeViewMatrix();
            projection = frustum.ComputeProjectionMatrix();
        } else {
            frame_stage(r, &view, &projection);
            engine.SetCameraState(view, projection);
        }
        // Storm only gathers the scene's own lights once it has a lighting
        // state, so always give it one: empty (no ambient, no fill) unless
        // a `usd` preview has no lights of its own.
        GlfSimpleLightVector extra_lights;
        GfVec4f ambient(0, 0, 0, 1);
        if (r.camera_light_if_unlit && !stage_has_lights(r.stage)) {
            GlfSimpleLight light;
            light.SetIsCameraSpaceLight(true);
            light.SetPosition(GfVec4f(0, 0, 0, 1));
            extra_lights.push_back(light);
            ambient = GfVec4f(0.05f, 0.05f, 0.05f, 1.0f);
        }
        GlfSimpleMaterial material;
        engine.SetLightingState(extra_lights, material, ambient);

        UsdImagingGLRenderParams render;
        render.frame = r.time;
        render.enableLighting = true;
        render.enableSceneLights = true;
        render.enableSceneMaterials = true;
        render.clearColor = r.clear;
        // Linear, scene-referred values: no display transform.
        render.colorCorrectionMode = HdxColorCorrectionTokens->disabled;
        render.cullStyle = UsdImagingGLCullStyle::CULL_STYLE_NOTHING;

        // Storm usually finishes in one pass; textures and MaterialX
        // shaders can take a few more while they load. Path tracers run
        // until they converge (or the render is cancelled).
        const int max_passes = storm ? 200 : 1000000;
        auto last_partial = std::chrono::steady_clock::now();
        for (int pass = 0; pass < max_passes; ++pass) {
            engine.Render(r.stage->GetPseudoRoot(), render);
            if (r.progress) r.progress(std::min(1.0f, float(pass + 1) / 4.0f));
            if (engine.IsConverged()) break;
            if (r.cancelled && r.cancelled()) break;
            const auto now = std::chrono::steady_clock::now();
            if (r.partial && std::chrono::duration<double>(now - last_partial).count() >= kPartialSeconds) {
                last_partial = now;
                Buffer so_far;
                if (read_buffer(engine, HdAovTokens->color, &so_far)) r.partial(colour_picture(so_far));
            }
        }

        Buffer colour;
        if (!read_buffer(engine, HdAovTokens->color, &colour)) {
            *error = who + " drew no colour picture";
            return false;
        }
        Picture& c = out->combined;
        c = colour_picture(colour);
        const size_t pixels = size_t(c.width) * c.height;
        auto same_size = [&](const Buffer& b) { return b.width == c.width && b.height == c.height; };
        bool wants_segment = false;
        for (const std::string& name : outputs) {
            if (name == "segment") {
                wants_segment = true;  // drawn on its own, below
                continue;
            }
            Buffer b;
            if (!read_buffer(engine, aov_for(name), &b) || !same_size(b)) {
                out->notes.push_back(who + " drew no " + name + " picture");
                continue;
            }
            Picture pic = blank(c.width, c.height);
            if (name == "depth") {
                // Window depth 0..1 to distance along the view axis; the
                // background (nothing drawn: depth 1) is far away, as in
                // Cycles.
                const GfMatrix4d inverse = projection.GetInverse();
                for (size_t p = 0; p < pixels; ++p) {
                    const float d = b.values[p * b.components];
                    double distance = 1e10;
                    if (d < 1.0f) {
                        const GfVec3d eye = inverse.Transform(GfVec3d(0, 0, 2.0 * d - 1.0));
                        distance = -eye[2];
                    }
                    for (int k = 0; k < 3; ++k) pic.rgba[p * 4 + k] = float(distance);
                    pic.rgba[p * 4 + 3] = 1.0f;
                }
            } else if (name == "normal") {
                // Eye space to world space; the background stays 0.
                const GfMatrix4d to_world = view.GetInverse();
                for (size_t p = 0; p < pixels; ++p) {
                    if (b.components < 3) break;
                    GfVec3d n(b.values[p * b.components], b.values[p * b.components + 1],
                              b.values[p * b.components + 2]);
                    if (n.GetLength() < 1e-6) continue;
                    n = to_world.TransformDir(n);
                    n.Normalize();
                    for (int k = 0; k < 3; ++k) pic.rgba[p * 4 + k] = float(n[k]);
                    pic.rgba[p * 4 + 3] = 1.0f;
                }
            } else if (name == "uv") {
                for (size_t p = 0; p < pixels; ++p) {
                    pic.rgba[p * 4] = b.values[p * b.components];
                    pic.rgba[p * 4 + 1] = b.components > 1 ? b.values[p * b.components + 1] : 0.0f;
                    pic.rgba[p * 4 + 3] = 1.0f;
                }
            }
            out->outputs[name] = std::move(pic);
        }
        // The segment picture, from ids drawn single-sampled (see
        // ShadowEngine::single_sample): the frame again, after every other
        // output has been read.
        if (wants_segment) {
            Buffer b;
            bool drawn = engine.single_sample(aovs);
            if (drawn) {
                for (int pass = 0; pass < max_passes; ++pass) {
                    engine.Render(r.stage->GetPseudoRoot(), render);
                    if (engine.IsConverged()) break;
                    if (r.cancelled && r.cancelled()) break;
                }
                drawn = read_buffer(engine, HdAovTokens->primId, &b) && same_size(b);
            }
            if (!drawn) {
                out->notes.push_back(who + " drew no segment picture");
            } else {
                Picture pic = blank(c.width, c.height);
                Buffer instances;
                const bool have_instances = read_buffer(engine, HdAovTokens->instanceId, &instances) &&
                                            same_size(instances) && !instances.ints.empty();
                std::map<std::pair<int, int>, GfVec3f> decoded;
                std::set<std::string> unknown;
                for (size_t p = 0; p < pixels && !b.ints.empty(); ++p) {
                    const int prim = b.ints[p * b.components];
                    if (prim < 0) continue;
                    const int instance =
                        have_instances ? instances.ints[p * instances.components] : -1;
                    const auto key = std::make_pair(prim, instance);
                    auto found = decoded.find(key);
                    if (found == decoded.end()) {
                        SdfPath hit, instancer;
                        int index = -1;
                        HdInstancerContext context;
                        GfVec3f colour(0.0f);
                        if (engine.DecodeIntersection(prim, instance, &hit, &instancer, &index,
                                                      &context)) {
                            // The prim, else the nearest of its parents or
                            // of the instances drawing it that has one.
                            std::vector<SdfPath> candidates = {hit, instancer};
                            for (const auto& entry : context) candidates.push_back(entry.first);
                            bool known = false;
                            for (SdfPath at : candidates) {
                                for (; !known && !at.IsEmpty() && at != SdfPath::AbsoluteRootPath();
                                     at = at.GetParentPath()) {
                                    auto match = r.segment_colours.find(at);
                                    if (match != r.segment_colours.end()) {
                                        colour = match->second;
                                        known = true;
                                    }
                                }
                            }
                            if (!known) unknown.insert(hit.GetString());
                        }
                        found = decoded.emplace(key, colour).first;
                    }
                    for (int k = 0; k < 3; ++k) pic.rgba[p * 4 + k] = found->second[k];
                    pic.rgba[p * 4 + 3] = 1.0f;
                }
                if (!unknown.empty()) {
                    out->notes.push_back("Segment: no colour for " +
                                         TfStringJoin(unknown.begin(), unknown.end(), ", "));
                }
                out->outputs["segment"] = std::move(pic);
            }
        }
    }
    return true;
}

}  // namespace

bool render_with_hydra(const RenderRequest& r, RenderResult* out, std::string* error) {
    const bool storm = r.plugin.IsEmpty() || r.plugin == TfToken("HdStormRendererPlugin");
    auto albedo = std::find(r.outputs.begin(), r.outputs.end(), "albedo");
    if (!storm || albedo == r.outputs.end()) return draw_with_hydra(r, out, error);
    // Storm: the picture and the other outputs first, then the albedo from
    // the same stage made unlit (make_unlit).
    RenderRequest lit = r;
    lit.outputs.erase(lit.outputs.begin() + (albedo - r.outputs.begin()));
    if (!draw_with_hydra(lit, out, error)) return false;
    if (r.cancelled && r.cancelled()) return true;
    make_unlit(r.stage);
    RenderRequest unlit = r;
    unlit.outputs.clear();
    unlit.shadows = false;
    unlit.shadows_beyond_distant = false;
    unlit.camera_light_if_unlit = false;
    unlit.clear = GfVec4f(0.0f);
    unlit.progress = nullptr;
    unlit.partial = nullptr;
    RenderResult drawn;
    std::string why;
    if (!draw_with_hydra(unlit, &drawn, &why)) {
        out->notes.push_back("Storm drew no albedo picture: " + why);
        return true;
    }
    Picture& pic = drawn.combined;
    for (size_t p = 0; p * 4 + 3 < pic.rgba.size(); ++p) pic.rgba[p * 4 + 3] = 1.0f;
    out->outputs["albedo"] = std::move(pic);
    return true;
}

}  // namespace operandi_hydra
