use anyhow::{Result, bail};
use gpui::AsyncApp;
use language::{
    LanguageConfig, LanguageName, LanguageQueries, LanguageRegistry, LoadedLanguage, LspAdapter, LspAdapterDelegate,
    LspInstaller, Toolchain,
};
use lsp::{LanguageServerBinary, LanguageServerName};
use std::{borrow::Cow, ffi::OsStr, future::Future, path::PathBuf, sync::Arc};

pub const SERVER: LanguageServerName = LanguageServerName::new_static("lean");

macro_rules! file {
    ($name:literal) => {
        include_str!(concat!("../languages/lean/", $name))
    };
}

fn config() -> Result<LanguageConfig> {
    Ok(LanguageConfig::from_toml(file!("config.toml"))?)
}

fn queries() -> LanguageQueries {
    LanguageQueries {
        highlights: Some(Cow::Borrowed(file!("highlights.scm"))),
        brackets: Some(Cow::Borrowed(file!("brackets.scm"))),
        indents: Some(Cow::Borrowed(file!("indents.scm"))),
        outline: Some(Cow::Borrowed(file!("outline.scm"))),
        injections: Some(Cow::Borrowed(file!("injections.scm"))),
        overrides: Some(Cow::Borrowed(file!("overrides.scm"))),
        text_objects: Some(Cow::Borrowed(file!("textobjects.scm"))),
        ..Default::default()
    }
}

pub fn register(languages: &LanguageRegistry) {
    let config = match config() {
        Ok(config) => config,
        Err(error) => {
            log::error!("Lean support is unavailable: {error:#}");
            return;
        }
    };
    languages.register_native_grammars([("lean", tree_sitter_lean::LANGUAGE)]);
    languages.register_lsp_adapter(config.name.clone(), Arc::new(LeanAdapter));
    languages.register_language(
        config.name.clone(),
        config.grammar.clone(),
        config.matcher.clone(),
        config.hidden,
        None,
        Arc::new(move || {
            let config = config.clone();
            Box::pin(async move {
                Ok(LoadedLanguage {
                    config,
                    queries: queries(),
                    context_provider: None,
                    toolchain_provider: None,
                    manifest_name: None,
                })
            })
        }),
    );
}

/// Runs the Lean server of the toolchain the project pins.
struct LeanAdapter;

impl LspAdapter for LeanAdapter {
    fn name(&self) -> LanguageServerName {
        SERVER
    }

    fn language_ids(&self) -> collections::HashMap<LanguageName, String> {
        [(LanguageName::new_static("Lean 4"), "lean4".into())].into_iter().collect()
    }
}

/// `lake serve` needs a package. A loose file is served by `lean` alone.
fn command(is_package: bool) -> (&'static str, &'static [&'static str]) {
    if is_package { ("lake", &["serve", "--"]) } else { ("lean", &["--server"]) }
}

impl LspInstaller for LeanAdapter {
    type BinaryVersion = ();

    async fn check_if_user_installed(
        &self,
        delegate: &Arc<dyn LspAdapterDelegate>,
        _: Option<Toolchain>,
        _: &AsyncApp,
    ) -> Option<LanguageServerBinary> {
        let root = delegate.worktree_root_path();
        let is_package = ["lakefile.toml", "lakefile.lean"].iter().any(|f| root.join(f).exists());
        let (program, arguments) = command(is_package);
        let path = match delegate.which(OsStr::new(program)).await {
            Some(path) => path,
            // elan's installer edits shell profiles that a desktop launch may not read.
            None => util::paths::home_dir().join(".elan/bin").join(program).canonicalize().ok()?,
        };
        Some(LanguageServerBinary {
            path,
            arguments: arguments.iter().map(Into::into).collect(),
            env: Some(delegate.shell_env().await),
        })
    }

    async fn fetch_latest_server_version(
        &self,
        _: &Arc<dyn LspAdapterDelegate>,
        _: bool,
        _: &mut AsyncApp,
    ) -> Result<()> {
        bail!("Lean is not installed. Install elan from https://lean-lang.org/install and reopen the file.")
    }

    fn fetch_server_binary(
        &self,
        _: (),
        _: PathBuf,
        _: &Arc<dyn LspAdapterDelegate>,
        _: AsyncApp,
    ) -> impl Future<Output = Result<LanguageServerBinary>> + use<> {
        async { bail!("Lean toolchains are managed by elan") }
    }

    async fn cached_server_binary(
        &self,
        _: PathBuf,
        _: &dyn LspAdapterDelegate,
        _: AsyncApp,
    ) -> Option<LanguageServerBinary> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_match_the_grammar() {
        let language: tree_sitter::Language = tree_sitter_lean::LANGUAGE.into();
        let q = queries();
        for (name, text) in [
            ("highlights", q.highlights),
            ("brackets", q.brackets),
            ("indents", q.indents),
            ("outline", q.outline),
            ("injections", q.injections),
            ("overrides", q.overrides),
            ("textobjects", q.text_objects),
        ] {
            tree_sitter::Query::new(&language, &text.unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        assert_eq!(config().unwrap().name.0.as_ref(), "Lean 4");
    }
}
