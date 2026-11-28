use crossterm::style::Color;

pub const FG_DEFAULT: Color = Color::Rgb {
    r: 212,
    g: 212,
    b: 212,
};
pub const BG_BLACK: Color = Color::Rgb { r: 0, g: 0, b: 0 };

// --- PALETTE DU FINDER ---
pub const FINDER_BORDER: Color = Color::White;
pub const FINDER_TEXT_MUTED: Color = Color::White;
pub const FINDER_DIR_COLOR: Color = Color::Blue;
pub const FINDER_FILE_COLOR: Color = Color::White;
pub const FINDER_ACTIVE_SELECT: Color = Color::White;

// --- VS Code Dark+ syntax palette ---
pub const CONSTANTS: Color = Color::Rgb {
    r: 79,
    g: 193,
    b: 255,
}; // #4FC1FF (Constantes, enums, booléens)
pub const NAMESPACES: Color = Color::Rgb {
    r: 78,
    g: 201,
    b: 176,
}; // #4EC9B0 (Modules, crates, namespaces)
pub const DIRECTIVES: Color = Color::Rgb {
    r: 197,
    g: 134,
    b: 192,
}; // #C586C0 (Macros, préprocesseur #include, attributs #[...])
pub const COMMENTS: Color = Color::Rgb {
    r: 106,
    g: 153,
    b: 85,
}; // #6A9955 (Commentaires, doc-comments)
pub const TYPES: Color = Color::Rgb {
    r: 78,
    g: 201,
    b: 176,
}; // #4EC9B0 (Structs, enums, traits, typedefs)
pub const FUNCTIONS: Color = Color::Rgb {
    r: 220,
    g: 220,
    b: 170,
}; // #DCDCAA (Fonctions, méthodes, cibles Makefile)
pub const KEYWORDS: Color = Color::Rgb {
    r: 86,
    g: 156,
    b: 214,
}; // #569CD6 (Mots-clés, modificateurs unsafe/mut/const)
pub const CONTROL: Color = Color::Rgb {
    r: 197,
    g: 134,
    b: 192,
}; // #C586C0 (if, else, match, for, while, return, loop)
pub const STRINGS: Color = Color::Rgb {
    r: 206,
    g: 145,
    b: 120,
}; // #CE9178 (Chaînes, chars, chemins)
pub const NUMBERS: Color = Color::Rgb {
    r: 181,
    g: 206,
    b: 168,
}; // #B5CEA8 (Entiers, flottants, hex, registres ASM)
pub const VARIABLES: Color = Color::Rgb {
    r: 156,
    g: 220,
    b: 254,
}; // #9CDCFE (Variables, paramètres, champs, registres)
pub const ESCAPES: Color = Color::Rgb {
    r: 215,
    g: 186,
    b: 125,
}; // #D7BA7D (Séquences d'échappement \n, \x00, regex)

pub const UI_BORDER_INACTIVE: Color = Color::Rgb { r: 0, g: 0, b: 0 };
pub const UI_BORDER_ACTIVE: Color = Color::Rgb {
    r: 130,
    g: 110,
    b: 190,
};
pub const UI_TEXT_MUTED: Color = Color::Rgb {
    r: 90,
    g: 100,
    b: 120,
};
pub const UI_DMENU_BG: Color = Color::Rgb {
    r: 36,
    g: 36,
    b: 36,
};
pub const UI_DMENU_FG: Color = Color::Rgb {
    r: 238,
    g: 238,
    b: 238,
};

/// Liste exhaustive des clés à passer à `HighlightConfiguration::configure`
pub const THEME_KEYS: &[&str] = &[
    "attribute",
    "boolean",
    "character",
    "character.special",
    "comment",
    "comment.block",
    "comment.documentation",
    "comment.line",
    "conditional",
    "constant",
    "constant.builtin",
    "constant.character",
    "constant.character.escape",
    "constant.language",
    "constant.macro",
    "constant.numeric",
    "constructor",
    "define",
    "embedded",
    "error",
    "exception",
    "field",
    "float",
    "function",
    "function.builtin",
    "function.call",
    "function.macro",
    "function.method",
    "function.method.call",
    "include",
    "integer",
    "keyword",
    "keyword.conditional",
    "keyword.control",
    "keyword.coroutine",
    "keyword.directive",
    "keyword.directive.define",
    "keyword.exception",
    "keyword.function",
    "keyword.import",
    "keyword.modifier",
    "keyword.operator",
    "keyword.repeat",
    "keyword.return",
    "keyword.storage",
    "keyword.type",
    "label",
    "lifetime",
    "macro",
    "method",
    "method.call",
    "module",
    "namespace",
    "number",
    "number.float",
    "operator",
    "parameter",
    "preproc",
    "primitive_type",
    "property",
    "punctuation",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.special",
    "repeat",
    "storageclass",
    "string",
    "string.escape",
    "string.regex",
    "string.special",
    "string.special.path",
    "string.special.symbol",
    "string_literal",
    "structure",
    "tag",
    "type",
    "type.builtin",
    "type.definition",
    "type.deprecated",
    "type.qualifier",
    "variable",
    "variable.builtin",
    "variable.member",
    "variable.parameter",
];

pub fn get_color_for_capture(capture_name: &str) -> Color {
    match capture_name {
        // 1. Commentaires & Documentation (Rust `///`, C `/** */`, ASM `;`)
        "comment"
        | "line_comment"
        | "block_comment"
        | "comment.line"
        | "comment.block"
        | "comment.documentation" => COMMENTS,

        // 2. Flux de contrôle & Retours (if, match, loop, return, break, goto, try/catch)
        "keyword.control"
        | "keyword.return"
        | "keyword.conditional"
        | "keyword.repeat"
        | "keyword.exception"
        | "keyword.coroutine"
        | "conditional"
        | "repeat"
        | "exception" => CONTROL,

        // 3. Préprocesseur, Attributs & Directives (#include, #define, #[derive], @attribute, asm)
        "attribute"
        | "keyword.directive"
        | "keyword.directive.define"
        | "keyword.import"
        | "preproc"
        | "include"
        | "define"
        | "macro"
        | "function.macro"
        | "constant.macro" => DIRECTIVES,

        // 4. Mots-clés système, modificateurs & stockage (fn, struct, unsafe, mut, pub, static, extern, const, volatile)
        "keyword" | "keyword.function" | "keyword.type" | "keyword.modifier"
        | "keyword.storage" | "keyword.operator" | "storageclass" | "type.qualifier" => KEYWORDS,

        // 5. Types, Structs, Enums, Traits, Primitives (u8, usize, int, void, Self, Vec)
        "type" | "primitive_type" | "type.builtin" | "type.definition" | "type.deprecated"
        | "structure" | "constructor" | "tag" => TYPES,

        // 6. Namespaces, Modules, Crates & Labels/Lifetimes ('a, 'static, std::, labels ASM)
        "namespace" | "module" | "label" | "lifetime" => NAMESPACES,

        // 7. Fonctions, Méthodes, Builtins & Cibles Makefile
        "function"
        | "function.builtin"
        | "function.call"
        | "function.method"
        | "function.method.call"
        | "method"
        | "method.call" => FUNCTIONS,

        // 8. Constantes, Enum variants & Booléens (None, Some, Ok, Err, NULL, true, false, EOF)
        "constant" | "constant.builtin" | "constant.language" | "boolean" => CONSTANTS,

        // 9. Nombres & Littéraux numériques (0xFF, 0b1010, 42u64, 3.14)
        "number" | "number.float" | "integer" | "float" | "constant.numeric" => NUMBERS,

        // 10. Chaînes de caractères, Chars, Chemins & Symboles (Makefile, Nix, C strings)
        "string"
        | "string_literal"
        | "string.special"
        | "string.special.path"
        | "string.special.symbol"
        | "character"
        | "constant.character" => STRINGS,

        // 11. Échappements & Regex (\n, \0, \x7f, %s)
        "string.escape" | "string.regex" | "constant.character.escape" | "character.special" => {
            ESCAPES
        }

        // 12. Variables, Paramètres, Champs de struct & Registres (self, this, eax, rax)
        "variable" | "variable.parameter" | "variable.member" | "parameter" | "field"
        | "property" => VARIABLES,
        "variable.builtin" => KEYWORDS, // `self`, `this`, `super` en bleu comme dans VS Code

        // 13. Opérateurs & Ponctuation (*, &, ->, ::, @, :, =)
        "operator" | "punctuation.special" => KEYWORDS,
        "punctuation" | "punctuation.bracket" | "punctuation.delimiter" => FG_DEFAULT,

        // Fallback intelligent pour les sous-captures non listées (ex: `keyword.control.rust`)
        _ => {
            if let Some((base, _)) = capture_name.rsplit_once('.') {
                get_color_for_capture(base)
            } else {
                FG_DEFAULT
            }
        }
    }
}
