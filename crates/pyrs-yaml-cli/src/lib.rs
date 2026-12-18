//! pyq — a jq/yq-style command-line tool over YAML, JSON, TOML and INI,
//! built directly on `pyrs-yaml-core`. YAML is the hub: everything parses
//! to the shared AST and converts back out; `fmt` is the only operation
//! that preserves comments and layout (it round-trips through the AST).
//!
//! The logic lives in this library (with a thin `main.rs` binary shim) so
//! benchmarks and tests can drive the components without spawning the
//! process.

pub mod compare;
pub mod compat;
pub mod json;
pub mod multidoc;
pub mod paths;
mod suggest;
pub mod verbs;

use clap::builder::TypedValueParser;
use clap::{Parser, Subcommand};
use pyrs_toml as toml;
use pyrs_yaml_core::ast::{CustomNode, NodeMap};
use pyrs_yaml_core::editing::Segment;
use pyrs_yaml_core::editing::plan;
use pyrs_yaml_core::parser::yaml::Schema;
use pyrs_yaml_core::{parser, serializer};
use std::borrow::Cow;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

/// The dialect contract, declared where a drop-in user will read it: `pyq --help`.
/// The compatibility shell states what it honours and what it refuses, because an
/// ignored flag would print a document the tool being replaced would not.
const DIALECT_HELP: &str = concat!(
    "pyq is a jq/yq-style processor over the pyrs-yaml core engine.\n",
    "\n",
    "Native grammar: `pyq <command> [args]` - fmt, get, set, delete, rename, move, append,\n",
    "insert, validate, frontmatter, sort-keys, diff, merge, to-json, to-toml, to-csv,\n",
    "to-xml, from-json, from-toml, from-ini, from-csv, from-xml, completion.\n",
    "\n",
    "Compatibility shell: an argv that does not start with a subcommand is read as `jq` 1.8\n",
    "or mikefarah `yq` v4, chosen by the name this binary was invoked as (`jq`, `yq`) or\n",
    "forced with `--as jq|yq`. It honours exactly what this build can answer with the same\n",
    "document the real tool prints:\n",
    "  expressions   a path (`.a.b`, `.list[]`, `$`), `.a.b = <literal>`, `del(<path>)`,\n",
    "                `select(<relpath OP literal>)`, one trailing `| select(...)` pipe\n",
    "  jq flags      -r/--raw-output (output is JSON otherwise)\n",
    "  yq flags      -r/--unwrapScalar (on by default), -i/--inplace, -N/--no-doc (on by\n",
    "                default), -o json|yaml, -p json|yaml|toml|ini\n",
    "Everything else is refused with the flag or construct named, never ignored: jq's\n",
    "--arg/--argjson/-s/-c/-S/--stream and any edit expression (pyq writes YAML, jq writes\n",
    "JSON), yq's -n/-e/-P/--split-exp/--front-matter/--xml-*/--lua-*/--csv-*; pipes other\n",
    "than one trailing select; and every function (keys, length, map, to_entries, env,\n",
    "...).\n",
    "\n",
    "Examples:\n",
    "  pyq get '.user.name' config.yaml\n",
    "  pyq from-xml document.xml --get '.root'\n",
    "\n",
    "Full documentation: https://759401524.github.io/pyrs-yaml/\n",
);

/// The one-line description clap puts in `-h`, `--help` and the no-argument
/// help. It names every input grammar this build can actually read.
const ABOUT: &str =
    "jq/yq-style processor for YAML, JSON/JSONC/JSON5, TOML, INI, CSV/TSV and XML (pyrs-yaml core)";

#[derive(Parser)]
#[command(
    name = "pyq",
    version,
    about = ABOUT,
    // clap's `-h` uses `about` and `--help` uses `long_about`; with no
    // `long_about`, long help falls back to the same `about`. The full dialect
    // contract lives in `after_help`, which both forms print, so `-h` and
    // `--help` are identical and subcommands keep their own help flags.
    after_help = DIALECT_HELP
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Round-trip a YAML document preserving comments, anchors and order.
    Fmt {
        /// Input file; omit or `-` for stdin.
        file: Option<PathBuf>,
        /// Wrap the document with an explicit `---` marker.
        #[arg(long)]
        explicit_start: bool,
        /// Process every document of a multi-document stream.
        #[arg(long, short = 'A')]
        all_docs: bool,
        /// Block-indent width per nesting level (default 2, like
        /// `pyrs-yaml fmt --indent`).
        #[arg(long, default_value_t = 2, value_name = "N")]
        indent: usize,
        /// Soft wrap column for plain scalars (0 disables wrapping).
        #[arg(long, default_value_t = 80, value_name = "N")]
        width: usize,
        /// Sort every mapping by key (whole document, serializer-level).
        #[arg(long)]
        sort_keys: bool,
        /// Rewrite the input file in place instead of printing.
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Extract a value at a path (`.a.b[0]`, `$` for the whole document).
    Get {
        /// JSONPath-lite selector.
        path: String,
        /// Input file; omit or `-` for stdin.
        file: Option<PathBuf>,
        #[command(flatten)]
        input: InputOpts,
        /// Process every document; docs without a match are skipped.
        #[arg(long, short = 'A')]
        all_docs: bool,
        #[command(flatten)]
        verbs: verbs::Verbs,
        #[arg(long)]
        /// Emit JSON instead of YAML.
        json: bool,
        #[arg(long)]
        /// Print bare scalars without document markers.
        raw: bool,
        /// Print a multi-match stream without the `---` separators between
        /// items (what yq v4 prints by default for `.a[]`).
        #[arg(long)]
        no_doc: bool,
    },
    /// Assign a value at a path (creates missing mappings with
    /// `--create-missing`; `$` replaces the whole document). Input is
    /// YAML (round-trip semantics, like `fmt`).
    Set {
        path: String,
        /// New value in YAML syntax; JSON works, being a YAML subset.
        value: String,
        file: Option<PathBuf>,
        #[arg(long)]
        create_missing: bool,
        /// Apply to every document where the path resolves; others keep
        /// their bytes.
        #[arg(long, short = 'A')]
        all_docs: bool,
        /// Rewrite the input file in place instead of printing.
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Remove a key or sequence element at a path.
    Delete {
        path: String,
        file: Option<PathBuf>,
        #[arg(long, short = 'A')]
        all_docs: bool,
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Rename the key addressed by PATH (keeps value, comments and
    /// layout through the splice engine).
    Rename {
        path: String,
        /// New key text (written as a plain scalar).
        new_key: String,
        file: Option<PathBuf>,
        #[arg(long, short = 'A')]
        all_docs: bool,
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Move the subtree at FROM to the existing destination path TO.
    Move {
        from: String,
        to: String,
        file: Option<PathBuf>,
        #[arg(long, short = 'A')]
        all_docs: bool,
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Append VALUE to the sequence at PATH.
    Append {
        path: String,
        /// New value in YAML syntax; JSON works, being a YAML subset.
        value: String,
        file: Option<PathBuf>,
        #[arg(long, short = 'A')]
        all_docs: bool,
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Insert VALUE into the sequence at PATH before index N (negative
    /// counts from the end).
    Insert {
        path: String,
        index: i64,
        value: String,
        file: Option<PathBuf>,
        #[arg(long, short = 'A')]
        all_docs: bool,
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Check that a file parses. Prints `ok`, exit 1 on any parse error.
    Validate {
        file: Option<PathBuf>,
        /// Input format; `auto` keys off the file extension. Without this
        /// a `pyproject.toml` would be fed to the YAML parser and rejected.
        #[arg(long, value_enum, default_value_t = Format::Auto)]
        input: Format,
        /// How to answer a repeated member name in JSON-family input
        /// (`--input json|jsonc|json5`, including `.json*` files reached
        /// through `auto`): `as_is` (default, last value wins at the first
        /// position), `last_wins` (the same, explicitly), `first_wins` (keep
        /// the first value and its position), or `error` (refuse the
        /// document). Other input formats are unaffected.
        #[arg(
            long,
            value_name = "POLICY",
            default_value = "as_is",
            value_parser = clap::builder::PossibleValuesParser::new([
                "as_is", "error", "last_wins", "first_wins",
            ])
            .map(|name| json::parse_duplicate_keys(&name).expect("vetted by PossibleValuesParser")),
        )]
        duplicate_keys: pyrs_json::JsonDuplicateKeys,
    },
    /// Extract Markdown front matter as YAML (`--body-out` splits the body).
    Frontmatter {
        file: Option<PathBuf>,
        #[arg(long)]
        body_out: Option<PathBuf>,
    },
    /// Sort the keys of the mapping at a path (one level; `$` sorts the
    /// document root).
    SortKeys {
        /// Target mapping path (`$` for the root).
        path: String,
        file: Option<PathBuf>,
        #[arg(long, short = 'A')]
        all_docs: bool,
        #[arg(long, short = 'i')]
        inplace: bool,
    },
    /// Compare two documents semantically: resolved values, structure and
    /// tags - comments, quoting and layout never appear. Lines are
    /// `- path: left`, `+ path: right`, `~ path: left -> right`; exit 0
    /// when identical, exit 1 when differences (engine errors also exit
    /// 1, but with a `pyq:` message on stderr and empty stdout).
    Diff {
        /// Base (left) document.
        base: PathBuf,
        /// Head (right) document.
        head: PathBuf,
        #[command(flatten)]
        input: InputOpts,
    },
    /// Deep-merge two documents, right-biased (yq `*+` shape): mappings
    /// recurse, sequences append (or replace with `--replace-arrays`),
    /// every other conflict lets the right node win with its style and
    /// comments intact. Emits YAML.
    Merge {
        /// Base (left) document.
        base: PathBuf,
        /// Overlay (right) document.
        head: PathBuf,
        /// Replace sequences instead of appending right items.
        #[arg(long)]
        replace_arrays: bool,
        #[command(flatten)]
        input: InputOpts,
    },
    /// Convert to JSON text.
    ToJson {
        file: Option<PathBuf>,
        #[command(flatten)]
        input: InputOpts,
        /// Emit a JSON array of all stream documents.
        #[arg(long, short = 'A')]
        all_docs: bool,
        /// Pretty-print with the given indent (0 = compact).
        #[arg(long, default_value_t = 2)]
        indent: usize,
        /// Emit JSONC: preserved leading/inline comments re-appear as
        /// `//` / `/* */` notes (RFC 8259 otherwise).
        #[arg(long, conflicts_with = "json5")]
        jsonc: bool,
        /// Emit JSON5: single-quoted strings where safer, `0x`/`.5`/`+7`/
        /// `Infinity`/`NaN` spellings, plus JSONC comments.
        #[arg(long)]
        json5: bool,
    },
    /// Convert to TOML text.
    ToToml {
        file: Option<PathBuf>,
        #[command(flatten)]
        input: InputOpts,
    },
    /// Convert to XML text.
    ToXml {
        file: Option<PathBuf>,
        #[command(flatten)]
        input: InputOpts,
    },
    /// Read JSON text, emit YAML (optionally a sub-extraction).
    FromJson {
        file: Option<PathBuf>,
        #[arg(long, default_value = "$")]
        get: String,
        #[command(flatten)]
        verbs: verbs::Verbs,
        /// Emit JSON (an identity check / re-serialization of the input).
        #[arg(long)]
        json: bool,
        #[arg(long)]
        raw: bool,
        /// Accept `// line` and `/* block */` comments (JSONC dialect).
        #[arg(long)]
        jsonc: bool,
        /// Accept JSON5 extensions: trailing commas, single-quoted strings,
        /// unquoted identifier keys, and line/block comments.
        #[arg(long)]
        json5: bool,
        /// How to answer a repeated member name: `as_is` (default, last value
        /// wins at the first position), `last_wins` (the same, explicitly),
        /// `first_wins` (keep the first value and its position), or `error`
        /// (refuse the document). The policy is applied while parsing, so
        /// `--json` re-serialization reflects the chosen policy too.
        #[arg(
            long,
            value_name = "POLICY",
            default_value = "as_is",
            value_parser = clap::builder::PossibleValuesParser::new([
                "as_is", "error", "last_wins", "first_wins",
            ])
            .map(|name| json::parse_duplicate_keys(&name).expect("vetted by PossibleValuesParser")),
        )]
        duplicate_keys: pyrs_json::JsonDuplicateKeys,
    },
    /// Read TOML text, emit YAML (optionally a sub-extraction).
    FromToml {
        file: Option<PathBuf>,
        #[arg(long, default_value = "$")]
        get: String,
        #[command(flatten)]
        verbs: verbs::Verbs,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        raw: bool,
    },
    /// Read INI text, emit YAML (values stay strings, as in `load_ini`).
    FromIni {
        file: Option<PathBuf>,
        #[arg(long, default_value = "$")]
        get: String,
        #[command(flatten)]
        verbs: verbs::Verbs,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        raw: bool,
    },
    /// Read CSV/TSV text, emit YAML (the header row becomes the keys).
    FromCsv {
        file: Option<PathBuf>,
        /// The dialect the file is written in; `auto` picks by extension.
        #[arg(long, value_enum, default_value_t = CsvDialect::Auto)]
        input: CsvDialect,
        #[arg(long, default_value = "$")]
        get: String,
        #[command(flatten)]
        verbs: verbs::Verbs,
        /// Emit JSON (an identity check / re-serialization of the input).
        #[arg(long)]
        json: bool,
        #[arg(long)]
        raw: bool,
        /// The file has no header row: every record is a sequence of cells.
        #[arg(long)]
        no_header: bool,
        /// Keep every cell a string: do not type it against the core schema.
        #[arg(long)]
        no_infer: bool,
    },
    /// Read XML text and emit YAML (DTD/entities are refused, not expanded).
    FromXml {
        /// Input file; omit or `-` for stdin.
        file: Option<PathBuf>,
        #[arg(long, default_value = "$")]
        get: String,
        #[command(flatten)]
        verbs: verbs::Verbs,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        raw: bool,
        /// Drop comments inside the root element.
        #[arg(long)]
        no_comments: bool,
        /// Drop processing instructions inside the root element.
        #[arg(long)]
        no_pi: bool,
    },
    /// Convert a YAML/JSON/TOML document to CSV text.
    ToCsv {
        file: Option<PathBuf>,
        /// The dialect the output is written in; `auto` picks by extension.
        #[arg(long, value_enum, default_value_t = CsvDialect::Auto)]
        input: CsvDialect,
        /// Write no header row.
        #[arg(long)]
        no_header: bool,
    },
    /// Print a shell completion script (bash, zsh, fish, ...).
    Completion {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
}

#[derive(clap::Args)]
pub struct InputOpts {
    /// Input format; `auto` keys off the file extension: `.json`, `.jsonc`
    /// and `.json5` use the native pyrs-json family, other extensions go
    /// through their own reader (YAML for the rest, with a TOML retry).
    #[arg(long, value_enum, default_value_t = Format::Auto)]
    pub input: Format,
    /// Scalar resolution schema for YAML input.
    #[arg(long, value_enum, default_value_t = SchemaKind::Core)]
    pub schema: SchemaKind,
    /// How to answer a repeated member name in JSON-family input
    /// (`--input json|jsonc|json5`, including `.json*` files reached through
    /// `--input auto`): `as_is` (default, last value wins at the first
    /// position), `last_wins` (the same, explicitly), `first_wins` (keep the
    /// first value and its position), or `error` (refuse the document with a
    /// message on stderr and exit 1). The whole JSON family shares one engine
    /// and this policy; other input formats are unaffected, and stdin needs an explicit
    /// `--input json|jsonc|json5` to leave the YAML path. `--schema` has no
    /// effect on JSON-family input.
    #[arg(
        long,
        value_name = "POLICY",
        default_value = "as_is",
        value_parser = clap::builder::PossibleValuesParser::new([
            "as_is", "error", "last_wins", "first_wins",
        ])
        .map(|name| json::parse_duplicate_keys(&name).expect("vetted by PossibleValuesParser")),
    )]
    pub duplicate_keys: pyrs_json::JsonDuplicateKeys,
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Format {
    Auto,
    Yaml,
    Json,
    /// JSON with `// line` and `/* block */` comments (TypeScript/VS Code
    /// dialects); parsed by the native `pyrs-json` engine so comments are
    /// carried on the AST.
    Jsonc,
    /// JSON5: trailing commas, single-quoted strings, unquoted identifier
    /// keys, comments, `.5`/`+7`/`Infinity`/`NaN` numbers.
    Json5,
    Toml,
    Ini,
    /// Comma-separated values. The header row names the columns and every
    /// record becomes a mapping, so a CSV file is a table rather than a
    /// document.
    Csv,
    /// Tab-separated values: the same engine with a tab where the comma was.
    Tsv,
    /// Extensible Markup Language: read-only, mapped into the shared AST.
    Xml,
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum SchemaKind {
    Core,
    Json,
    Failsafe,
    Yaml11,
}

/// The CSV dialect a `from-csv` / `to-csv` run uses.
///
/// The delimiter is a choice the two verbs share, so it gets its own
/// vocabulary rather than borrowing the source-format one: `pyq from-csv
/// --input tsv rows.tsv` says "this is a TSV", and nothing else does.
#[derive(Clone, Copy, clap::ValueEnum, PartialEq, Eq)]
pub enum CsvDialect {
    /// Pick by the file extension (`.csv` -> comma, `.tsv` -> tab); stdin
    /// reads as comma-separated.
    Auto,
    /// Comma-separated values.
    Csv,
    /// Tab-separated values.
    Tsv,
}

impl CsvDialect {
    /// The delimiter this dialect names.
    ///
    /// `auto` resolves by the file extension, which is how `pyq from-csv
    /// rows.tsv` finds the tab without being told; a file whose extension
    /// says nothing (and stdin) reads as comma-separated.
    pub fn delimiter(self, path_hint: Option<&Path>) -> pyrs_csv::Delimiter {
        match self {
            Self::Csv => pyrs_csv::Delimiter::Comma,
            Self::Tsv => pyrs_csv::Delimiter::Tab,
            Self::Auto => match path_hint
                .and_then(|p| p.extension())
                .and_then(|e| e.to_str())
            {
                Some("tsv") | Some("tab") => pyrs_csv::Delimiter::Tab,
                _ => pyrs_csv::Delimiter::Comma,
            },
        }
    }
}

impl From<SchemaKind> for Schema {
    fn from(k: SchemaKind) -> Self {
        match k {
            SchemaKind::Core => Schema::Core,
            SchemaKind::Json => Schema::Json,
            SchemaKind::Failsafe => Schema::Failsafe,
            SchemaKind::Yaml11 => Schema::Yaml1_1,
        }
    }
}

/// Process entry that honours the jq / yq calling surface: a native argv goes to
/// clap untouched, a shell-shaped one is translated first, and a refusal is the
/// whole output - nothing runs.
pub fn main_from_env() -> ! {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let (planned, dialect) = match compat::plan(&argv) {
        Ok(planned) => planned,
        Err(why) => {
            let _ = writeln!(std::io::stderr(), "pyq: {why}");
            std::process::exit(2);
        }
    };
    let cli = Cli::parse_from(planned);
    let Some(_dialect) = dialect else { run(cli) };
    // A path the document does not carry is an answer rather than a failure for
    // either tool this shell imitates: jq and mikefarah yq both print `null` and
    // exit 0, while native `get` keeps reporting one. A stream the filters emptied
    // prints nothing and exits 0. Both checks are on the error's type, not its
    // text, so an unrelated failure cannot be turned into either answer.
    match run_command(cli.command) {
        Ok(()) => std::process::exit(0),
        Err(e) if e.downcast_ref::<PathNotFound>().is_some() => {
            println!("null");
            std::process::exit(0)
        }
        Err(e) if e.downcast_ref::<NoMatchesAfterFilters>().is_some() => std::process::exit(0),
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "pyq: {e}");
            std::process::exit(1);
        }
    }
}

/// Process entry: parse argv, dispatch, map errors to `pyq: <msg>` + exit 1.
pub fn run(cli: Cli) -> ! {
    match run_command(cli.command) {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "pyq: {e}");
            std::process::exit(1);
        }
    }
}

/// Dispatch one parsed command (exposed for benches and harnesses).
pub fn run_command(cmd: Command) -> Result<(), Box<dyn std::error::Error>> {
    match cmd {
        Command::Fmt {
            file,
            explicit_start,
            all_docs,
            indent,
            width,
            sort_keys,
            inplace,
        } => {
            let src = read_input(&file)?;
            let opts = serializer::SerializeOptions {
                explicit_start,
                indent_size: indent,
                indent_mapping: indent,
                indent_sequence: indent,
                width,
                sort_keys,
                ..Default::default()
            };
            if all_docs {
                let docs = parser::parse_all(&src, Schema::Core)?;
                let mut out = String::new();
                for doc in &docs {
                    out.push_str("---\n");
                    out.push_str(&serializer::to_yaml_with_options(doc, &opts)?);
                }
                write_text(&out, &file, inplace)?;
            } else {
                let ast = parser::parse(&src, Schema::Core)?;
                let out = serializer::to_yaml_with_options(&ast, &opts)?;
                write_text(&out, &file, inplace)?;
            }
        }
        Command::Get {
            path,
            file,
            input,
            all_docs,
            verbs,
            json,
            raw,
            no_doc,
        } => {
            let src = read_input(&file)?;
            let docs = load_docs(&src, file.as_deref(), &input, all_docs)?;
            let sel = paths::parse_path(&path)?;
            let stream: Vec<&CustomNode> = docs.iter().flat_map(|d| sel.select_all(d)).collect();
            emit_with_verbs(stream, &verbs, json, raw, no_doc, &path)?;
        }
        Command::Set {
            path,
            value,
            file,
            create_missing,
            all_docs,
            inplace,
        } => {
            let src = read_input(&file)?;
            let v = parser::parse(&value, Schema::Core)?;
            let segs = segments_of(&paths::parse_path(&path)?)?;
            let text = stream_edit(&src, all_docs, &path, |node, offs| {
                plan::set_path(node, &segs, v.clone(), true, &src, offs, create_missing)
                    .map(|u| vec![u])
            })?;
            write_text(&text, &file, inplace)?;
        }
        Command::Delete {
            path,
            file,
            all_docs,
            inplace,
        } => {
            let src = read_input(&file)?;
            let segs = segments_of(&paths::parse_path(&path)?)?;
            let text = stream_edit(&src, all_docs, &path, |node, offs| {
                plan::delete_path(node, &segs, &src, offs).map(|u| vec![u])
            })?;
            write_text(&text, &file, inplace)?;
        }
        Command::Rename {
            path,
            new_key,
            file,
            all_docs,
            inplace,
        } => {
            let src = read_input(&file)?;
            let segs = segments_of(&paths::parse_path(&path)?)?;
            let text = stream_edit(&src, all_docs, &path, |node, offs| {
                plan::rename_path(node, &segs, &new_key, &src, offs).map(|u| vec![u])
            })?;
            write_text(&text, &file, inplace)?;
        }
        Command::Move {
            from,
            to,
            file,
            all_docs,
            inplace,
        } => {
            let src = read_input(&file)?;
            let from_segs = segments_of(&paths::parse_path(&from)?)?;
            let to_segs = segments_of(&paths::parse_path(&to)?)?;
            let text = stream_edit(&src, all_docs, &from, |node, offs| {
                plan::move_path(node, &from_segs, &to_segs, &src, offs)
            })?;
            write_text(&text, &file, inplace)?;
        }
        Command::Append {
            path,
            value,
            file,
            all_docs,
            inplace,
        } => {
            let src = read_input(&file)?;
            let v = parser::parse(&value, Schema::Core)?;
            let segs = segments_of(&paths::parse_path(&path)?)?;
            let text = stream_edit(&src, all_docs, &path, |node, offs| {
                plan::append_path(node, &segs, v.clone(), &src, offs).map(|u| vec![u])
            })?;
            write_text(&text, &file, inplace)?;
        }
        Command::Insert {
            path,
            index,
            value,
            file,
            all_docs,
            inplace,
        } => {
            let src = read_input(&file)?;
            let v = parser::parse(&value, Schema::Core)?;
            let segs = segments_of(&paths::parse_path(&path)?)?;
            let text = stream_edit(&src, all_docs, &path, |node, offs| {
                plan::insert_path(node, &segs, index, v.clone(), &src, offs).map(|u| vec![u])
            })?;
            write_text(&text, &file, inplace)?;
        }
        Command::Validate {
            file,
            input,
            duplicate_keys,
        } => {
            let src = read_input(&file)?;
            let input_opts = InputOpts {
                input,
                schema: SchemaKind::Core,
                duplicate_keys,
            };
            // Route through the shared loader so a .toml/.json/.ini file is
            // checked with its own parser; `validate` used to hardcode YAML
            // and rejected every real config file in the wild. Only an
            // explicitly named YAML/JSON format has a document stream to walk;
            // `auto` must resolve the extension first, so it goes through
            // `load_source` instead of the stream splitter.
            let streamable = matches!(input, Format::Yaml | Format::Json);
            load_docs(&src, file.as_deref(), &input_opts, streamable)?;
            emit_str("ok\n")?;
        }
        Command::Frontmatter { file, body_out } => {
            let src = read_input(&file)?;
            let (fm, body) = split_front_matter(&src)?;
            let node = parser::parse(&fm, Schema::Core)?;
            emit_str(&serializer::to_yaml(&node))?;
            if let Some(p) = body_out {
                std::fs::write(p, body)?;
            }
        }
        Command::SortKeys {
            path,
            file,
            all_docs,
            inplace,
        } => {
            let src = read_input(&file)?;
            let segs = segments_of(&paths::parse_path(&path)?)?;
            let text = stream_edit(&src, all_docs, &path, |node, offs| {
                plan::sort_keys_path(node, &segs, &src, offs).map(|u| vec![u])
            })?;
            write_text(&text, &file, inplace)?;
        }
        Command::Diff { base, head, input } => {
            let a = load(&Some(base), &input)?;
            let b = load(&Some(head), &input)?;
            let lines = compare::diff(&a, &b, Schema::from(input.schema));
            if !lines.is_empty() {
                for line in &lines {
                    println!("{line}");
                }
                std::process::exit(1);
            }
        }
        Command::Merge {
            base,
            head,
            replace_arrays,
            input,
        } => {
            let a = load(&Some(base), &input)?;
            let b = load(&Some(head), &input)?;
            let mode = if replace_arrays {
                compare::ArrayMode::Replace
            } else {
                compare::ArrayMode::Append
            };
            let merged = compare::merge(&a, &b, mode);
            emit_str(&serializer::to_yaml(&merged))?;
        }
        Command::ToJson {
            file,
            input,
            all_docs,
            indent,
            jsonc,
            json5,
        } => {
            let src = read_input(&file)?;
            let docs = load_docs(&src, file.as_deref(), &input, all_docs)?;
            // Dialect dispatch: `--json5` > `--jsonc` > plain JSON. The
            // comment-preserving JSONC/JSON5 writers come straight from
            // `pyrs-json`; leading/inline comments carried on the AST
            // re-appear as `//` / `/* */` notes.
            let render = |d: &CustomNode| -> Result<String, String> {
                Ok(if json5 {
                    if indent == 0 {
                        json::node_to_json5(d)?
                    } else {
                        json::node_to_json5_pretty(d, indent)?
                    }
                } else if jsonc {
                    if indent == 0 {
                        json::node_to_jsonc(d)?
                    } else {
                        json::node_to_jsonc_pretty(d, indent)?
                    }
                } else if indent == 0 {
                    json::node_to_json(d)?
                } else {
                    json::node_to_json_pretty(d, indent)?
                })
            };
            // -A emits a JSON array of documents (Python CLI parity);
            // otherwise the single document renders as before. The #107
            // native engine replaces the historical
            // `serde_json::Value::Array` intermediate: each doc is
            // serialised independently and joined textually so
            // indentation stays identical.
            let text = if all_docs || docs.len() > 1 {
                let mut parts = Vec::with_capacity(docs.len());
                for d in &docs {
                    parts.push(render(d)?);
                }
                if indent == 0 {
                    format!("[{}]", parts.join(","))
                } else {
                    format!("[\n{}\n]", parts.join(",\n"))
                }
            } else {
                render(&docs[0])?
            };
            let mut out = text;
            out.push('\n');
            emit_str(&out)?;
        }
        Command::ToToml { file, input } => {
            let node = load(&file, &input)?;
            emit_str(&toml::to_toml(&node)?)?;
        }
        Command::ToXml { file, input } => {
            let node = load(&file, &input)?;
            emit_str(&pyrs_xml::to_xml(&node)?)?;
        }
        Command::FromJson {
            file,
            get,
            verbs,
            json,
            raw,
            jsonc,
            json5,
            duplicate_keys,
        } => {
            let src = read_input(&file)?;
            // `--json5` subsumes `--jsonc`: JSON5 enables comments plus
            // the other three extensions, so a caller passing both flags
            // gets JSON5 without an error.
            let node = if json5 {
                json::json_to_node_json5_with_policy(&src, duplicate_keys)?
            } else if jsonc {
                json::json_to_node_jsonc_with_policy(&src, duplicate_keys)?
            } else {
                json::json_to_node_with_policy(&src, duplicate_keys)?
            };
            emit_selected(&node, &get, &verbs, json, raw)?;
        }
        Command::FromToml {
            file,
            get,
            verbs,
            json,
            raw,
        } => {
            let node = toml::from_toml(&read_input(&file)?)?;
            emit_selected(&node, &get, &verbs, json, raw)?;
        }
        Command::FromIni {
            file,
            get,
            verbs,
            json,
            raw,
        } => {
            let node = ini_to_node(&read_input(&file)?)?;
            emit_selected(&node, &get, &verbs, json, raw)?;
        }
        Command::FromCsv {
            file,
            input,
            get,
            verbs,
            json,
            raw,
            no_header,
            no_infer,
        } => {
            let src = read_input(&file)?;
            // The dialect decides the delimiter; `auto` reads the extension.
            let options = pyrs_csv::CsvOptions {
                delimiter: input.delimiter(file.as_deref()),
                header: !no_header,
                infer_types: !no_infer,
                ..pyrs_csv::CsvOptions::default()
            };
            let node = pyrs_csv::from_csv_with_options(&src, &options)?;
            emit_selected(&node, &get, &verbs, json, raw)?;
        }
        Command::FromXml {
            file,
            get,
            verbs,
            json,
            raw,
            no_comments,
            no_pi,
        } => {
            let src = read_input(&file)?;
            let options = pyrs_xml::XmlOptions {
                comments: !no_comments,
                processing_instructions: !no_pi,
                ..pyrs_xml::XmlOptions::default()
            };
            let node = pyrs_xml::from_xml_with_options(&src, &options)?;
            emit_selected(&node, &get, &verbs, json, raw)?;
        }
        Command::ToCsv {
            file,
            input,
            no_header,
        } => {
            let src = read_input(&file)?;
            // The source is read by the extension - a `.json` file is JSON, a
            // `.toml` file is TOML - and the dialect says which separator the
            // output carries.
            let node = load_source(
                &src,
                file.as_deref(),
                &InputOpts {
                    input: Format::Auto,
                    schema: SchemaKind::Core,
                    // ToCsv never exposes the flag: its source is always
                    // `Format::Auto`, and the JSONC/JSON5 branches keep the
                    // historical dialect default (AsIs = last-wins).
                    duplicate_keys: pyrs_json::JsonDuplicateKeys::AsIs,
                },
            )?;
            let options = pyrs_csv::CsvOptions {
                delimiter: input.delimiter(file.as_deref()),
                header: !no_header,
                ..pyrs_csv::CsvOptions::default()
            };
            emit_str(&pyrs_csv::to_csv_text_with_options(&node, &options)?)?;
        }
        Command::Completion { shell } => {
            let mut cmd = <Cli as clap::CommandFactory>::command();
            clap_complete::generate(shell, &mut cmd, "pyq", &mut std::io::stdout());
        }
    }
    Ok(())
}

/// Shared tail for the `from-*` converters: optional path step, then output.
fn emit_selected(
    node: &CustomNode,
    path: &str,
    verbs: &verbs::Verbs,
    json: bool,
    raw: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let sel = paths::parse_path(path)?;
    emit_with_verbs(sel.select_all(node), verbs, json, raw, false, path)
}

/// Verb pipeline over a match stream, then output; `--join` collapses the
/// stream into one scalar first.
fn emit_with_verbs(
    stream: Vec<&CustomNode>,
    verbs: &verbs::Verbs,
    json: bool,
    raw: bool,
    no_doc: bool,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let missed = stream.is_empty();
    let stream = verbs
        .apply(stream, path)
        .map_err(|e| -> Box<dyn std::error::Error> {
            // The verb pipeline reports its own failures as sentences and keeps its
            // fail-fast on a broken predicate, so the two cases the shell has to tell
            // apart - a plain selector miss and a stream the filters emptied - are
            // turned into their types here.
            if e == format!("no matches after filters: {path}") {
                Box::new(NoMatchesAfterFilters(path.to_string()))
            } else if missed && e == format!("path not found: {path}") {
                Box::new(PathNotFound(path.to_string()))
            } else {
                e.into()
            }
        })?;
    if let Some(text) = verbs.render_join(&stream)? {
        return emit_value(&CustomNode::plain_scalar(text), json, raw);
    }
    emit_matched(&stream, json, raw, no_doc, path)
}

/// jq-stream output: zero matches is an error, one match prints plainly, many print
/// as a multi-document YAML stream (or, with `--json`, each match rendered the way
/// one match is rendered - the shape `jq` writes per output value).
/// A path the document does not carry. Typed rather than a bare string because the
/// compatibility shell has to tell this one failure from every other one it reports:
/// `jq` and mikefarah `yq` answer `null` and exit 0, while native `get` keeps exiting 1.
#[derive(Debug)]
struct PathNotFound(String);

impl std::fmt::Display for PathNotFound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "path not found: {}", self.0)
    }
}

impl std::error::Error for PathNotFound {}

/// The verbs emptied a stream that was not empty. Native `get` reports it as a
/// failure; `jq` and mikefarah `yq` print nothing and answer 0, so the shell needs
/// this apart from a selector miss - which is a `null`, while this is silence.
#[derive(Debug)]
struct NoMatchesAfterFilters(String);

impl std::fmt::Display for NoMatchesAfterFilters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no matches after filters: {}", self.0)
    }
}

impl std::error::Error for NoMatchesAfterFilters {}

fn emit_matched(
    found: &[&CustomNode],
    json: bool,
    raw: bool,
    no_doc: bool,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    match found.len() {
        0 => Err(Box::new(PathNotFound(path.to_string()))),
        1 => {
            emit_value(found[0], json, raw)?;
            Ok(())
        }
        _ => {
            let mut out = String::new();
            if json {
                // One rendered value per match, exactly as one match is rendered:
                // `jq` pretty-prints every top-level output and never emits the
                // compact form a shared loop here used to write.
                for node in found {
                    emit_value(node, true, raw)?;
                }
                return Ok(());
            }
            for node in found {
                if !no_doc {
                    out.push_str("---\n");
                }
                out.push_str(&serializer::to_yaml(node));
            }
            emit_str(&out)
        }
    }
}

/// Translate a parsed selector into core edit segments; wildcards are a
/// query-only feature and never address a single editable node.
fn segments_of(sel: &paths::Selector) -> Result<Vec<Segment<'static>>, String> {
    sel.segments()
        .iter()
        .map(|s| match s {
            paths::Seg::Key(k) => Ok(Segment::Key(Cow::Owned(k.clone()))),
            paths::Seg::Index(i) => Ok(Segment::Index(*i)),
            paths::Seg::Wildcard => Err("cannot edit through a wildcard".to_string()),
        })
        .collect()
}

/// The shared plan engine reports stable i18n keys (the bindings resolve
/// them through a catalog); the CLI renders them as path-aware sentences.
fn plan_error(e: &str, path: &str) -> String {
    match e {
        "missing-path" => format!("path not found: {path}"),
        "cannot-edit-alias" => format!("cannot edit through an alias: {path}"),
        "create-needs-mapping" => format!("cannot create {path}: parent is not a mapping"),
        "index-out-of-range-edit" => format!("index out of range: {path}"),
        "not-a-sequence" => format!("not a sequence: {path}"),
        "edit-error" => "edit failed".to_string(),
        other => other.to_string(),
    }
}

/// Layout-pinned edit over one document or, with `--all-docs`, over a
/// stream through `MultiDocEditor`: per-document splice state isolates
/// failures - a plan error skips that doc (its original segment bytes
/// are emitted verbatim), and only an all-miss command errors.
fn stream_edit(
    src: &str,
    all_docs: bool,
    path: &str,
    plan: impl Fn(
        &mut CustomNode,
        Option<&[usize]>,
    ) -> Result<Vec<pyrs_yaml_core::editing::DirtyUnit>, String>,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut docs = if all_docs {
        parser::parse_all(src, Schema::Core)?
    } else {
        vec![parser::parse(src, Schema::Core)?]
    };
    let mut ed = multidoc::MultiDocEditor::new(src, &docs);
    let mut applied = 0usize;
    let mut last_err: Option<String> = None;
    for (i, doc) in docs.iter_mut().enumerate() {
        if let Err(e) = ed.edit(i, doc, |node, offs| plan(node, offs)) {
            if !all_docs {
                return Err(plan_error(&e, path).into());
            }
            last_err = Some(e);
            continue;
        }
        applied += 1;
    }
    if applied == 0 {
        let e = last_err.unwrap_or_else(|| "missing-path".to_string());
        return Err(plan_error(&e, path).into());
    }
    Ok(ed.finalize(&docs))
}

/// Resolve `Format::Auto` from the path hint; an explicit format passes
/// through unchanged. Both loaders must agree on this: otherwise a `.json`
/// file would take the pyrs-json single-document path in `load_source` and
/// the YAML stream path in `load_docs`.
fn resolve_format(input: &InputOpts, path_hint: Option<&Path>) -> Format {
    match input.input {
        Format::Auto => match path_hint
            .and_then(|f| f.extension())
            .and_then(|e| e.to_str())
        {
            Some("json") => Format::Json,
            Some("jsonc") => Format::Jsonc,
            Some("json5") => Format::Json5,
            Some("toml") => Format::Toml,
            Some("ini") => Format::Ini,
            Some("csv") => Format::Csv,
            Some("tsv") => Format::Tsv,
            Some("xml") => Format::Xml,
            _ => Format::Yaml,
        },
        f => f,
    }
}

/// Whether the source carries a YAML `---` document separator. A line whose
/// whole content is `---` (optionally followed by a YAML comment) cannot
/// occur inside a valid JSON document, so this is an unambiguous refusal
/// signal rather than a heuristic on JSON string contents.
fn has_document_separator(src: &str) -> bool {
    src.lines().any(|line| {
        let trimmed = line.trim();
        trimmed == "---" || trimmed.starts_with("--- ")
    })
}

/// Load one document, or every document with `--all-docs` (YAML streams
/// only; JSON is single-document, and other formats have no stream concept).
pub fn load_docs(
    src: &str,
    path_hint: Option<&Path>,
    input: &InputOpts,
    all_docs: bool,
) -> Result<Vec<CustomNode>, Box<dyn std::error::Error>> {
    if !all_docs {
        return Ok(vec![load_source(src, path_hint, input)?]);
    }
    let format = resolve_format(input, path_hint);
    if matches!(
        format,
        Format::Toml
            | Format::Ini
            | Format::Jsonc
            | Format::Json5
            | Format::Csv
            | Format::Tsv
            | Format::Xml
    ) {
        return Err("--all-docs only applies to YAML or JSON input".into());
    }
    if matches!(format, Format::Json) {
        // JSON has no multi-document grammar. Refuse a YAML stream instead
        // of silently switching engines behind the same `--input json` flag.
        if has_document_separator(src) {
            return Err(
                "--input json --all-docs does not accept YAML multi-document streams: '---' \
                 is not JSON; omit --all-docs or use a JSON array"
                    .into(),
            );
        }
        return Ok(vec![json::json_to_node_with_policy(
            src,
            input.duplicate_keys,
        )?]);
    }
    Ok(parser::parse_all(src, Schema::from(input.schema))?)
}

/// Split `---\n<yaml>\n---\n<body>`; mirrors the Python CLI's frontmatter
/// fences (`---` or `...` closing the block).
fn split_front_matter(src: &str) -> Result<(String, String), Box<dyn std::error::Error>> {
    let rest = src
        .strip_prefix("---\n")
        .or_else(|| src.strip_prefix("---\r\n"))
        .ok_or("no front matter")?;
    let mut consumed = 0usize;
    for line in rest.split_inclusive('\n') {
        let t = line.trim_end_matches(['\n', '\r']);
        if t == "---" || t == "..." {
            return Ok((
                rest[..consumed].to_string(),
                rest[consumed + line.len()..].to_string(),
            ));
        }
        consumed += line.len();
    }
    Err("unterminated front matter".into())
}

/// Load according to --input (auto: extension, else YAML/JSON superset,
/// with a TOML retry on failure).
pub fn load(
    file: &Option<PathBuf>,
    input: &InputOpts,
) -> Result<CustomNode, Box<dyn std::error::Error>> {
    let src = read_input(file)?;
    load_source(&src, file.as_deref(), input)
}

/// Format dispatch over an in-memory source; `path_hint` drives the
/// extension-based auto-detection (None for stdin).
pub fn load_source(
    src: &str,
    path_hint: Option<&Path>,
    input: &InputOpts,
) -> Result<CustomNode, Box<dyn std::error::Error>> {
    let format = resolve_format(input, path_hint);
    Ok(match format {
        Format::Yaml => parser::parse(src, Schema::from(input.schema))?,
        // The whole JSON family goes through the native pyrs-json engine.
        // Strict JSON, JSONC and JSON5 differ only in grammar; the
        // duplicate-key policy and the JSON-style diagnostics are shared.
        // JSONC/JSON5 additionally carry comments onto the AST slots for
        // `to-json --jsonc` round-trips. `--schema` is a YAML-only knob.
        Format::Json => json::json_to_node_with_policy(src, input.duplicate_keys)?,
        Format::Jsonc => json::json_to_node_jsonc_with_policy(src, input.duplicate_keys)?,
        Format::Json5 => json::json_to_node_json5_with_policy(src, input.duplicate_keys)?,
        Format::Toml => match toml::from_toml(src) {
            Ok(node) => node,
            // auto mode guesses wrong without an extension; retry as YAML.
            Err(toml_err) if matches!(input.input, Format::Auto) => {
                parser::parse(src, Schema::from(input.schema)).map_err(|_| toml_err)?
            }
            Err(e) => return Err(e.into()),
        },
        Format::Ini => ini_to_node(src)?,
        // CSV/TSV: one engine, two delimiters. The header row names the
        // columns, so a table is a sequence of mappings.
        Format::Csv => csv_to_node(src, pyrs_csv::Delimiter::Comma)?,
        Format::Tsv => csv_to_node(src, pyrs_csv::Delimiter::Tab)?,
        Format::Xml => pyrs_xml::from_xml(src)?,
        Format::Auto => unreachable!("resolved above"),
    })
}

/// A CSV/TSV document as the shared AST.
fn csv_to_node(
    src: &str,
    delimiter: pyrs_csv::Delimiter,
) -> Result<CustomNode, Box<dyn std::error::Error>> {
    let options = pyrs_csv::CsvOptions {
        delimiter,
        ..pyrs_csv::CsvOptions::default()
    };
    Ok(pyrs_csv::from_csv_with_options(src, &options)?)
}

/// `{section: {key: str}}` as an all-quoted AST, mirroring `load_ini`
/// output (strings must never re-resolve).
pub fn ini_to_node(src: &str) -> Result<CustomNode, Box<dyn std::error::Error>> {
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut current: Option<usize> = None;
    for line in src.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if let Some(rest) = t.strip_prefix('[') {
            let name = rest.trim_end_matches(']').trim();
            sections.push((name.to_string(), Vec::new()));
            current = Some(sections.len() - 1);
            continue;
        }
        let Some(idx) = current else {
            return Err(format!("INI key before any section: {t}").into());
        };
        let Some((k, v)) = t.split_once(['=', ':']) else {
            return Err(format!("malformed INI line: {t}").into());
        };
        sections[idx]
            .1
            .push((k.trim().to_string(), v.trim().to_string()));
    }
    let mut map: NodeMap<CustomNode, CustomNode> = NodeMap::default();
    for (name, pairs) in sections {
        let mut vals: NodeMap<CustomNode, CustomNode> = NodeMap::default();
        for (k, v) in pairs {
            vals.insert(
                CustomNode::double_quoted_scalar(k),
                CustomNode::double_quoted_scalar(v),
            );
        }
        map.insert(
            CustomNode::plain_scalar(name),
            CustomNode::plain_mapping(vals),
        );
    }
    Ok(CustomNode::plain_mapping(map))
}

/// Shared tail for edit commands: in-place rewrite or stdout.
fn write_text(
    text: &str,
    file: &Option<PathBuf>,
    inplace: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if inplace {
        let f = file.as_ref().ok_or("--inplace requires a file argument")?;
        if f.as_os_str() == "-" {
            return Err("--inplace cannot write to stdin".into());
        }
        std::fs::write(f, text)?;
    } else {
        emit_str(text)?;
    }
    Ok(())
}

/// A verb expecting a document would block forever on an interactive stdin.
/// clig.dev says display help and quit rather than appear hung.
const STDIN_TTY_HELP: &str = concat!(
    "stdin is a terminal; pyq needs a document from a pipe or a file.\n",
    "Examples:\n",
    "  pyq get '.user.name' config.yaml\n",
    "  cat config.yaml | pyq get '.user.name'\n",
);

/// `None` and `-` both mean stdin; an explicit file never triggers the guard,
/// even when stdin is interactive.
fn read_input(file: &Option<PathBuf>) -> Result<String, Box<dyn std::error::Error>> {
    read_input_with_tty(file, std::io::stdin().is_terminal())
}

/// The guard is a parameter so both sides are testable without a pseudo-
/// terminal; the process entry always passes the real detection.
fn read_input_with_tty(
    file: &Option<PathBuf>,
    stdin_is_terminal: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    let from_stdin = match file {
        None => true,
        Some(f) => f.as_os_str() == "-",
    };
    if from_stdin && stdin_is_terminal {
        return Err(STDIN_TTY_HELP.into());
    }
    match file {
        Some(f) if !from_stdin => Ok(std::fs::read_to_string(f)?),
        _ => {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf)?;
            Ok(buf)
        }
    }
}

fn emit_value(node: &CustomNode, json: bool, raw: bool) -> Result<(), Box<dyn std::error::Error>> {
    // `raw` wins over `json` the way it does in jq and in yq v4's default: a bare
    // scalar is unwrapped, a container is still rendered in the requested format.
    if raw && let CustomNode::Scalar { value, .. } = node {
        println!("{value}");
        return Ok(());
    }
    if json {
        let text = json::node_to_json_pretty(node, 2)?;
        println!("{text}");
        return Ok(());
    }
    print!("{}", serializer::to_yaml(node));
    Ok(())
}

fn emit_str(text: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut so = std::io::stdout();
    so.write_all(text.as_bytes())?;
    so.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tty_stdin_answers_with_help_instead_of_blocking() {
        let err = read_input_with_tty(&None, true).unwrap_err().to_string();
        assert!(err.contains("stdin is a terminal"), "{err}");
        assert!(err.contains("pyq get"), "{err}");
        assert!(!err.contains("did you mean"), "{err}");
        let err = read_input_with_tty(&Some(PathBuf::from("-")), true)
            .unwrap_err()
            .to_string();
        assert_eq!(err, STDIN_TTY_HELP);
    }

    #[test]
    fn an_explicit_file_ignores_the_tty_guard() {
        let dir = std::env::temp_dir().join(format!("pyq-tty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doc.yaml");
        std::fs::write(&path, "a: 1\n").unwrap();
        let text = read_input_with_tty(&Some(path), true).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(text, "a: 1\n");
    }
}
