fn main() {
    #[cfg(feature = "gizlet-drm")]
    {
        println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_DRM_DIR");
        let dir = std::env::var("GIZLET_RAYLIB_DRM_DIR").expect(
            "GIZLET_RAYLIB_DRM_DIR must point to the directory containing DRM+GLES2 libraylib.a",
        );
        println!("cargo:rustc-link-search=native={dir}");
        println!("cargo:rustc-link-lib=static=raylib");
        println!("cargo:rustc-link-lib=GLESv2");
        println!("cargo:rustc-link-lib=EGL");
        println!("cargo:rustc-link-lib=drm");
        println!("cargo:rustc-link-lib=gbm");
        println!("cargo:rustc-link-lib=m");
        println!("cargo:rustc-link-lib=pthread");
        println!("cargo:rustc-link-lib=dl");
        println!("cargo:rustc-link-lib=rt");
    }
}
