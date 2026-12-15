load("@rules_cc//cc:cc_import.bzl", "cc_import")
load("@rules_cc//cc:objc_library.bzl", "objc_library")

config_setting(name = "sim_arm64", values = {"cpu": "ios_sim_arm64"})
config_setting(name = "sim_x86_64", values = {"cpu": "ios_x86_64"})

cc_import(
    name = "archive",
    static_library = select({
        ":sim_arm64": "sim-arm64/libexora_native_core.a",
        ":sim_x86_64": "sim-x86_64/libexora_native_core.a",
        "//conditions:default": "device/libexora_native_core.a",
    }),
)

objc_library(
    name = "ExoraRustCore",
    module_name = "ExoraRustCore",
    enable_modules = True,
    hdrs = ["include/ExoraRustCore.h"],
    includes = ["include"],
    sdk_dylibs = ["iconv"],
    linkopts = ["-Wl,-u,_EXORA_RUST_CORE_MARKER"],
    deps = [":archive"],
    visibility = ["//visibility:public"],
)
