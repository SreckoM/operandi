// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The Operandi contributors
//
// The Hydra render delegates installed beside the helper (Storm always;
// others when their plug-ins are on its plugin path), and `operandi-hydra
// list`, which tells Operandi about them: one Renderer entry each, with
// the render settings the delegate declares and the outputs it can make.
// The format is in docs/guide/src/kits/renderers.md ("Listing
// renderers").
#include "helper.h"

#include <pxr/base/js/json.h>
#include <pxr/base/js/value.h>
#include <pxr/imaging/hd/aov.h>
#include <pxr/imaging/hd/driver.h>
#include <pxr/imaging/hgi/hgi.h>
#include <pxr/imaging/hgi/tokens.h>
#include <pxr/usdImaging/usdImagingGL/engine.h>

#include <algorithm>
#include <cctype>
#include <iostream>

PXR_NAMESPACE_USING_DIRECTIVE

namespace operandi_hydra {

namespace {

const TfToken& storm_plugin() {
    static const TfToken id("HdStormRendererPlugin");
    return id;
}

// A renderer name Operandi can store (`<kit>.<name>`: lower-case
// letters, digits and `_`, starting with a letter, at most 32): the
// plugin id without its "Hd" and "RendererPlugin".
std::string name_for(const TfToken& plugin) {
    if (plugin == storm_plugin()) return "storm";
    std::string s = plugin.GetString();
    if (s.rfind("Hd", 0) == 0) s = s.substr(2);
    for (const char* tail : {"RendererPlugin", "Plugin"}) {
        const std::string t(tail);
        if (s.size() > t.size() && s.compare(s.size() - t.size(), t.size(), t) == 0) {
            s.resize(s.size() - t.size());
            break;
        }
    }
    std::string out;
    for (char c : s) {
        out += std::isalnum(static_cast<unsigned char>(c))
                   ? char(std::tolower(static_cast<unsigned char>(c)))
                   : '_';
    }
    if (out.empty() || !std::isalpha(static_cast<unsigned char>(out[0]))) out = "r" + out;
    if (out.size() > 32) out.resize(32);
    return out;
}

std::string label_for(const TfToken& plugin) {
    if (plugin == storm_plugin()) return "Storm (Hydra)";
    std::string name = UsdImagingGLEngine::GetRendererDisplayName(plugin);
    if (name.empty()) name = plugin.GetString();
    return name + " (Hydra)";
}

JsValue json_of(const VtValue& v) {
    if (v.IsHolding<bool>()) return JsValue(v.UncheckedGet<bool>());
    if (v.IsHolding<int>()) return JsValue(v.UncheckedGet<int>());
    if (v.IsHolding<unsigned int>()) return JsValue(int64_t(v.UncheckedGet<unsigned int>()));
    if (v.IsHolding<int64_t>()) return JsValue(v.UncheckedGet<int64_t>());
    if (v.IsHolding<float>()) return JsValue(double(v.UncheckedGet<float>()));
    if (v.IsHolding<double>()) return JsValue(v.UncheckedGet<double>());
    if (v.IsHolding<std::string>()) return JsValue(v.UncheckedGet<std::string>());
    if (v.IsHolding<TfToken>()) return JsValue(v.UncheckedGet<TfToken>().GetString());
    return JsValue();
}

const char* type_name(UsdImagingGLRendererSetting::Type t) {
    switch (t) {
        case UsdImagingGLRendererSetting::TYPE_FLAG: return "bool";
        case UsdImagingGLRendererSetting::TYPE_INT: return "int";
        case UsdImagingGLRendererSetting::TYPE_FLOAT: return "float";
        case UsdImagingGLRendererSetting::TYPE_STRING: return "string";
    }
    return "string";
}

// Settings the scene itself decides (the Environment's camera
// visibility, scene lights and materials, shadows), so the Render item
// doesn't offer them.
bool operandi_drives(const TfToken& key) {
    static const char* const keys[] = {"domeLightCameraVisibility", "enableSceneMaterials",
                                       "enableSceneLights", "enableShadows"};
    for (const char* k : keys) {
        if (key == k) return true;
    }
    return false;
}

// The ORS outputs a delegate's AOVs feed (storm.cpp reads them). Storm
// also makes `albedo`, from a second, unlit drawing (storm.cpp).
std::vector<std::string> outputs_from(const TfTokenVector& aovs, bool storm) {
    auto has = [&](const TfToken& t) { return std::find(aovs.begin(), aovs.end(), t) != aovs.end(); };
    std::vector<std::string> out = {"combined"};
    if (has(HdAovTokens->depth)) out.push_back("depth");
    if (has(HdAovTokens->Neye)) out.push_back("normal");
    if (has(HdAovTokensMakePrimvar(TfToken("st")))) out.push_back("uv");
    if (has(HdAovTokens->primId)) out.push_back("segment");
    if (storm) out.push_back("albedo");
    return out;
}

}  // namespace

std::vector<Delegate> installed_delegates() {
    std::vector<Delegate> out;
    for (const TfToken& plugin : UsdImagingGLEngine::GetRendererPlugins()) {
        out.push_back({plugin, name_for(plugin), label_for(plugin)});
    }
    // Storm first: it's the one every kit has.
    std::stable_sort(out.begin(), out.end(), [](const Delegate& a, const Delegate& b) {
        return (a.plugin == storm_plugin()) > (b.plugin == storm_plugin());
    });
    return out;
}

bool delegate_named(const std::string& name, Delegate* out) {
    const std::string wanted = name.empty() ? "storm" : name;
    for (const Delegate& d : installed_delegates()) {
        if (d.name == wanted) {
            *out = d;
            return true;
        }
    }
    if (wanted == "storm") {
        *out = {storm_plugin(), "storm", "Storm (Hydra)"};
        return true;
    }
    return false;
}

int list_delegates() {
    JsArray renderers;
    std::string gpu_error;
    HgiUniquePtr hgi = make_hgi(&gpu_error);
    const bool gpu = bool(hgi);
    for (const Delegate& d : installed_delegates()) {
        JsObject entry;
        entry["name"] = JsValue(d.name);
        entry["label"] = JsValue(d.label);
        entry["plugin"] = JsValue(d.plugin.GetString());
        bool supported = false;
        JsArray settings;
        JsArray outputs;
        if (gpu) {
            UsdImagingGLEngine::Parameters params;
            params.driver = HdDriver{HgiTokens->renderDriver, VtValue(hgi.get())};
            params.rendererPluginId = d.plugin;
            params.gpuEnabled = true;
            UsdImagingGLEngine engine(params);
            supported = engine.GetCurrentRendererId() == d.plugin;
            if (supported) {
                for (const UsdImagingGLRendererSetting& s : engine.GetRendererSettingsList()) {
                    if (operandi_drives(s.key)) continue;
                    const JsValue def = json_of(s.defValue);
                    if (def.IsNull()) continue;  // A value kind Operandi can't edit.
                    JsObject setting;
                    setting["key"] = JsValue(s.key.GetString());
                    setting["label"] = JsValue(s.name);
                    setting["type"] = JsValue(std::string(type_name(s.type)));
                    setting["default"] = def;
                    settings.push_back(JsValue(setting));
                }
                for (const std::string& o : outputs_from(engine.GetRendererAovs(), d.plugin == storm_plugin())) {
                    outputs.push_back(JsValue(o));
                }
            }
        }
        entry["supported"] = JsValue(supported);
        if (!supported) {
            entry["reason"] = JsValue(std::string(
                gpu ? "its plug-in didn't load" : "this computer's graphics card can't run Hydra"));
        }
        entry["settings"] = JsValue(settings);
        entry["outputs"] = JsValue(outputs);
        renderers.push_back(JsValue(entry));
    }
    JsObject doc;
    doc["protocol"] = JsValue(2);
    doc["renderers"] = JsValue(renderers);
    std::cout << JsWriteToString(JsValue(doc)) << std::endl;
    return 0;
}

}  // namespace operandi_hydra
