pub fn scene_csp(source: &str) -> String {
    format!(
        "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' {source}; \
         style-src 'unsafe-inline' {source}; img-src {source} data: blob:; \
         media-src {source} blob:; font-src {source} data:; connect-src {source}; \
         base-uri 'none'; form-action 'none'; sandbox allow-scripts"
    )
}
