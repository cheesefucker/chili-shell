use std::{env, path::PathBuf};

const HEADERS: &str = "
#include <libavcodec/avcodec.h>
#include <libavfilter/avfilter.h>
#include <libavfilter/buffersink.h>
#include <libavfilter/buffersrc.h>
#include <libavutil/hwcontext.h>
#include <libavutil/hwcontext_drm.h>
#include <libavutil/opt.h>
";

fn main() {
    let bindings = bindgen::Builder::default()
        .header_contents("av.h", HEADERS)
        .allowlist_function("(av|avcodec|avfilter)_.*")
        .allowlist_type("AV.*")
        .allowlist_var("AV_.*|AVERROR.*")
        .default_enum_style(bindgen::EnumVariation::ModuleConsts)
        // The names of these alone say what they are.
        .constified_enum("_bindgen_ty_.*")
        .constified_enum("AV_BUFFERSRC.*")
        .layout_tests(false)
        .generate_comments(false)
        .generate()
        .expect("the headers of ffmpeg are needed, and libclang");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it"));
    bindings.write_to_file(out.join("av.rs")).expect("it can be written");
    for library in ["avcodec", "avfilter", "avutil"] {
        println!("cargo:rustc-link-lib={library}");
    }
}
