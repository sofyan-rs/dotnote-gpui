//! The languages known to `code_highlight`: for each, its keywords, comment
//! markers and the other small rules its scanner needs. Ported from Dotnote for
//! Android (`CodeHighlight.kt`) so a code block looks the same on both.

use std::collections::HashSet;
use std::sync::LazyLock;

/// How a language's text is scanned.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Code,
    Markup,
    Css,
    Yaml,
    Toml,
    Diff,
    Markdown,
}

pub(crate) struct Language {
    pub names: &'static [&'static str],
    pub keywords: HashSet<&'static str>,
    pub literals: HashSet<&'static str>,
    /// Built-in type names (`i32`, `string`); PascalCase names are types anyway when `semantic`.
    pub types: HashSet<&'static str>,
    /// Built-in functions or commands.
    pub functions: HashSet<&'static str>,
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    pub quotes: &'static str,
    /// Python's triple-quoted strings.
    pub triple_quotes: bool,
    /// SQL keywords are written in any case.
    pub ignore_case: bool,
    pub mode: Mode,
    /// A programming language: types, constants, calls and properties are told apart.
    pub semantic: bool,
    /// `@Name` is an annotation or decorator.
    pub annotations: bool,
    /// A string followed by `:` is a key.
    pub key_strings: bool,
    /// `$name` is a variable.
    pub dollar_vars: bool,
    /// `@name` is an instance variable (Ruby).
    pub at_vars: bool,
    /// `:name` is a symbol (Ruby).
    pub symbols: bool,
    /// `--flag` and `-f` are options (shell).
    pub flags: bool,
    /// `name!(...)` is a macro call (Rust).
    pub macros: bool,
    /// `#[derive(...)]` attributes (Rust).
    pub rust_attrs: bool,
    /// `#include <x>` (C family).
    pub preprocessor: bool,
    /// The word after one of these is a function name (`fun`, `def`).
    pub decl_functions: HashSet<&'static str>,
    /// The word after one of these is a type name (`class`, `struct`).
    pub decl_types: HashSet<&'static str>,
}

/// The language for a fence info string like "kotlin", "ts", "py", "Bash",
/// "rust title=x". Unknown or missing: plain (only strings and numbers).
pub(crate) fn language_of(info: Option<&str>) -> &'static Language {
    let name = info
        .and_then(|info| info.split_whitespace().next())
        .unwrap_or("")
        .to_lowercase();
    LANGUAGES
        .iter()
        .find(|language| language.names.contains(&name.as_str()))
        .unwrap_or(&*PLAIN)
}

const C_LIKE_COMMENTS: &[&str] = &["//"];
const C_BLOCK: (&str, &str) = ("/*", "*/");

fn words(text: &'static str) -> HashSet<&'static str> {
    text.split(' ').filter(|word| !word.is_empty()).collect()
}

fn base() -> Language {
    Language {
        names: &[],
        keywords: HashSet::new(),
        literals: HashSet::new(),
        types: HashSet::new(),
        functions: HashSet::new(),
        line_comments: &[],
        block_comment: None,
        quotes: "\"'",
        triple_quotes: false,
        ignore_case: false,
        mode: Mode::Code,
        semantic: false,
        annotations: false,
        key_strings: false,
        dollar_vars: false,
        at_vars: false,
        symbols: false,
        flags: false,
        macros: false,
        rust_attrs: false,
        preprocessor: false,
        decl_functions: HashSet::new(),
        decl_types: HashSet::new(),
    }
}

static PLAIN: LazyLock<Language> = LazyLock::new(base);

const SQL_KEYWORDS: &str = "select from where and or not insert into values update set delete create table drop alter index join left right inner outer on as group by order having limit offset distinct null is in like primary key foreign references default union all case when then else end exists";

const JS_KEYWORDS: &str = "import export from default function return const let var if else for while do switch case break continue new class extends try catch finally throw async await yield typeof instanceof in of this super interface type enum implements public private protected readonly as static get set declare namespace module abstract keyof satisfies is infer void delete with debugger package";

static LANGUAGES: LazyLock<Vec<Language>> = LazyLock::new(|| {
    vec![
        Language {
            names: &["kotlin", "kt", "kts"],
            keywords: words(
                "package import class interface object fun val var if else when for while do return break continue try catch finally throw in is as this super private public protected internal override open abstract data sealed enum companion suspend inline const lateinit by where typealias init constructor vararg crossinline noinline reified out tailrec external expect actual annotation operator infix get set field value",
            ),
            literals: words("null true false"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            triple_quotes: true,
            semantic: true,
            annotations: true,
            decl_functions: words("fun"),
            decl_types: words("class interface object typealias"),
            ..base()
        },
        Language {
            names: &["java"],
            keywords: words(
                "package import class interface enum extends implements new return if else for while do switch case default break continue try catch finally throw throws this super public private protected static final abstract synchronized volatile transient native instanceof var record sealed permits yield assert void",
            ),
            literals: words("null true false"),
            types: words("int long double float boolean char byte short"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            triple_quotes: true,
            semantic: true,
            annotations: true,
            decl_types: words("class interface enum record"),
            ..base()
        },
        Language {
            names: &["javascript", "js", "jsx", "mjs", "cjs"],
            keywords: words(JS_KEYWORDS),
            literals: words("null undefined true false NaN Infinity"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            quotes: "\"'`",
            semantic: true,
            annotations: true,
            decl_functions: words("function"),
            decl_types: words("class interface enum"),
            ..base()
        },
        Language {
            names: &["typescript", "ts", "tsx"],
            keywords: words(JS_KEYWORDS),
            literals: words("null undefined true false NaN Infinity"),
            types: words("string number boolean any never unknown object symbol bigint"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            quotes: "\"'`",
            semantic: true,
            annotations: true,
            decl_functions: words("function"),
            decl_types: words("class interface enum type namespace"),
            ..base()
        },
        Language {
            names: &["python", "py"],
            keywords: words(
                "def class return if elif else for while in not and or is import from as with try except finally raise pass break continue lambda yield global nonlocal async await del assert self cls",
            ),
            literals: words("None True False"),
            types: words("int str float bool list dict set tuple bytes object type"),
            line_comments: &["#"],
            triple_quotes: true,
            semantic: true,
            annotations: true,
            decl_functions: words("def"),
            decl_types: words("class"),
            ..base()
        },
        Language {
            names: &["rust", "rs"],
            keywords: words(
                "fn let mut const static struct enum impl trait pub use mod crate self Self super match if else for while loop return break continue as in ref move async await where type unsafe dyn union extern",
            ),
            literals: words("true false Some None Ok Err"),
            types: words(
                "i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 bool char str",
            ),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            quotes: "\"",
            semantic: true,
            macros: true,
            rust_attrs: true,
            decl_functions: words("fn"),
            decl_types: words("struct enum trait type union"),
            ..base()
        },
        Language {
            names: &["go", "golang"],
            keywords: words(
                "package import func return var const type struct interface map chan go defer if else for range switch case default break continue select fallthrough goto",
            ),
            literals: words("nil true false iota"),
            types: words(
                "int int8 int16 int32 int64 uint uint8 uint16 uint32 uint64 uintptr float32 float64 string bool byte rune error any",
            ),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            quotes: "\"'`",
            semantic: true,
            decl_functions: words("func"),
            decl_types: words("type"),
            ..base()
        },
        Language {
            names: &["c", "h"],
            keywords: words(
                "if else for while do switch case default break continue return goto typedef struct union enum sizeof static extern const volatile register inline auto restrict",
            ),
            literals: words("NULL true false"),
            types: words(
                "int char short long float double void unsigned signed size_t bool uint8_t uint16_t uint32_t uint64_t int8_t int16_t int32_t int64_t FILE",
            ),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            semantic: true,
            preprocessor: true,
            decl_types: words("struct union enum"),
            ..base()
        },
        Language {
            names: &["cpp", "cc", "cxx", "hpp", "hh", "c++"],
            keywords: words(
                "if else for while do switch case default break continue return goto typedef struct union enum sizeof static extern const volatile inline auto class namespace template typename using new delete public private protected virtual override final constexpr this try catch throw operator explicit friend mutable noexcept static_cast dynamic_cast reinterpret_cast const_cast decltype",
            ),
            literals: words("NULL nullptr true false"),
            types: words(
                "int char short long float double void unsigned signed size_t bool uint8_t uint16_t uint32_t uint64_t int8_t int16_t int32_t int64_t string vector map",
            ),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            semantic: true,
            preprocessor: true,
            decl_types: words("struct union enum class namespace"),
            ..base()
        },
        Language {
            names: &["csharp", "cs", "c#"],
            keywords: words(
                "using namespace class struct interface enum public private protected internal static readonly const virtual override abstract sealed async await new return if else for foreach while do switch case default break continue try catch finally throw var in is as this base get set partial record void out ref params yield lock typeof delegate event",
            ),
            literals: words("null true false"),
            types: words("int long string bool double float decimal char byte object dynamic"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            triple_quotes: true,
            semantic: true,
            decl_types: words("class struct interface enum record"),
            ..base()
        },
        Language {
            names: &["php"],
            keywords: words(
                "function class interface trait extends implements public private protected static final abstract namespace use new return if else elseif for foreach while do switch case default break continue try catch finally throw echo print isset empty unset array fn match as instanceof const global yield require require_once include include_once",
            ),
            literals: words("true false null TRUE FALSE NULL"),
            types: words("int string bool float array object mixed void self parent"),
            line_comments: &["//", "#"],
            block_comment: Some(C_BLOCK),
            semantic: true,
            dollar_vars: true,
            decl_functions: words("function"),
            decl_types: words("class interface trait"),
            ..base()
        },
        Language {
            names: &["ruby", "rb"],
            keywords: words(
                "def class module end if elsif else unless case when while until for in do begin rescue ensure raise return yield break next redo retry self super then and or not alias undef lambda proc require require_relative include extend attr_accessor attr_reader attr_writer private public protected puts",
            ),
            literals: words("true false nil"),
            line_comments: &["#"],
            quotes: "\"'`",
            semantic: true,
            at_vars: true,
            symbols: true,
            decl_functions: words("def"),
            decl_types: words("class module"),
            ..base()
        },
        Language {
            names: &["swift"],
            keywords: words(
                "import class struct enum protocol extension func var let if else guard switch case default for while repeat in return break continue throw throws try catch defer do init deinit self super static public private internal fileprivate open final override lazy weak unowned mutating inout is as where async await typealias subscript associatedtype some any",
            ),
            literals: words("true false nil"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            triple_quotes: true,
            semantic: true,
            annotations: true,
            decl_functions: words("func"),
            decl_types: words("class struct enum protocol extension typealias"),
            ..base()
        },
        Language {
            names: &["dart"],
            keywords: words(
                "import export library part class abstract extends implements with mixin enum typedef extension on static final const var late required factory get set if else for while do switch case default break continue return try catch finally throw rethrow new async await yield sync is as in this super void dynamic covariant external operator",
            ),
            literals: words("true false null"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            triple_quotes: true,
            semantic: true,
            annotations: true,
            decl_types: words("class mixin enum typedef extension"),
            ..base()
        },
        Language {
            names: &["bash", "sh", "shell", "zsh", "console"],
            keywords: words(
                "if then else elif fi for while until do done case esac function return in local export echo exit source cd sudo",
            ),
            functions: words(
                "git npm npx yarn pnpm docker kubectl pip python python3 node cargo make cat ls grep sed awk curl wget chmod chown mkdir rm cp mv touch kill ssh scp tar find xargs brew apt gradle adb",
            ),
            line_comments: &["#"],
            dollar_vars: true,
            flags: true,
            ..base()
        },
        Language {
            names: &["json", "jsonc"],
            literals: words("true false null"),
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            quotes: "\"",
            key_strings: true,
            ..base()
        },
        Language {
            names: &["yaml", "yml"],
            literals: words("true false null yes no on off True False Null"),
            line_comments: &["#"],
            mode: Mode::Yaml,
            key_strings: true,
            ..base()
        },
        Language {
            names: &["toml"],
            literals: words("true false"),
            line_comments: &["#"],
            triple_quotes: true,
            mode: Mode::Toml,
            ..base()
        },
        Language {
            names: &["html", "htm", "xhtml", "xml", "svg", "xaml", "plist"],
            mode: Mode::Markup,
            ..base()
        },
        Language {
            names: &["css"],
            block_comment: Some(C_BLOCK),
            mode: Mode::Css,
            ..base()
        },
        Language {
            names: &["scss", "less", "sass"],
            line_comments: C_LIKE_COMMENTS,
            block_comment: Some(C_BLOCK),
            mode: Mode::Css,
            ..base()
        },
        Language {
            names: &["sql", "sqlite", "postgres", "mysql"],
            keywords: words(SQL_KEYWORDS),
            line_comments: &["--"],
            block_comment: Some(C_BLOCK),
            ignore_case: true,
            ..base()
        },
        Language {
            names: &["diff", "patch"],
            mode: Mode::Diff,
            ..base()
        },
        Language {
            names: &["markdown", "md"],
            mode: Mode::Markdown,
            ..base()
        },
    ]
});
