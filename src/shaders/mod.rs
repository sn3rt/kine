//! Optional paired WGSL (`wgpu`) and GLSL ES 1.00 (`GLES2`) shader snippet
//! `&str` constants (`feature = "shaders"`).
//!
//! Consumers compose only the snippets they need into their existing shader
//! pipelines (`forn`'s `POST_PRELUDE` in WGSL, `oxin`'s GLES2 fragment shaders)
//! without changing rendering backends.

pub mod gles2;
pub mod wgsl;

#[cfg(test)]
mod tests {
    use super::{gles2, wgsl};

    #[test]
    fn wgsl_snippets_have_expected_signatures() {
        assert!(wgsl::SIMPLEX2D.contains("fn kine_simplex2d(p: vec2<f32>, seed: f32) -> f32"));
        assert!(wgsl::CRT_COLLAPSE.contains("fn kine_crt_collapse_params("));
        assert!(
            wgsl::CRT_COLLAPSE.contains("fn kine_crt_collapse(uv: vec2<f32>, t: f32) -> vec4<f32>")
        );
        assert!(wgsl::EMBER_DISSOLVE.contains("fn kine_ember("));
        assert!(wgsl::EMBER_DISSOLVE
            .contains("fn kine_ember_mask(uv: vec2<f32>, t: f32, seed: f32) -> vec2<f32>"));
        assert!(wgsl::SHOCKWAVE.contains("fn kine_shockwave_params("));
        assert!(wgsl::SHOCKWAVE
            .contains("fn kine_shockwave(uv: vec2<f32>, origin: vec2<f32>, t: f32) -> vec3<f32>"));
        assert!(wgsl::CURSOR_SMEAR.contains("fn kine_cursor_smear("));
        assert!(wgsl::EMBER_RAMP.contains("fn kine_ember_ramp(heat: f32) -> vec3<f32>"));
    }

    #[test]
    fn gles2_snippets_have_expected_signatures_and_no_forbidden_tokens() {
        assert!(gles2::SIMPLEX2D.contains("float kine_simplex2d(vec2 p, float seed)"));
        assert!(gles2::CRT_COLLAPSE.contains(
            "vec4 kine_crt_collapse_params(vec2 uv, float t, float split_t, float min_line_thickness)"
        ));
        assert!(gles2::CRT_COLLAPSE.contains("vec4 kine_crt_collapse(vec2 uv, float t)"));
        assert!(gles2::EMBER_DISSOLVE.contains("vec4 kine_ember("));
        assert!(
            gles2::EMBER_DISSOLVE.contains("vec2 kine_ember_mask(vec2 uv, float t, float seed)")
        );
        assert!(gles2::SHOCKWAVE.contains(
            "vec3 kine_shockwave_params(vec2 uv, vec2 origin, float t, float width, float amplitude)"
        ));
        assert!(gles2::SHOCKWAVE.contains("vec3 kine_shockwave(vec2 uv, vec2 origin, float t)"));
        assert!(gles2::EMBER_RAMP.contains("vec3 kine_ember_ramp(float heat)"));

        let forbidden = [
            "vec2<f32>",
            "vec3<f32>",
            "vec4<f32>",
            "^",
            "&",
            "<<",
            ">>",
            "let ",
        ];
        for src in [
            gles2::SIMPLEX2D,
            gles2::CRT_COLLAPSE,
            gles2::EMBER_DISSOLVE,
            gles2::SHOCKWAVE,
            gles2::EMBER_RAMP,
        ] {
            assert!(!src.trim().is_empty());
            for tok in forbidden {
                assert!(
                    !src.contains(tok),
                    "forbidden GLES3/WGSL token `{tok}` found in GLES2 shader"
                );
            }
        }
    }
}
