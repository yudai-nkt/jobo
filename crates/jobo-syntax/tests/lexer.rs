use jobo_syntax::{Code, Keyword, LexOptions, LineIndex, Punct, TokenKind, lex};

fn kinds(src: &str) -> Vec<TokenKind> {
    lex(src, LexOptions::default())
        .tokens
        .into_iter()
        .map(|t| t.kind)
        .collect()
}

fn codes(src: &str) -> Vec<Code> {
    lex(src, LexOptions::default())
        .diagnostics
        .into_iter()
        .map(|d| d.kind.code())
        .collect()
}

#[test]
fn longest_token() {
    assert_eq!(
        kinds("#{"),
        [TokenKind::Punct(Punct::HashBrace), TokenKind::Eof]
    );
    assert_eq!(
        kinds(":="),
        [TokenKind::Punct(Punct::ColonEq), TokenKind::Eof]
    );
    let k = kinds("Set<L>=");
    assert_eq!(k[k.len() - 2], TokenKind::Punct(Punct::GtEq));
    assert_eq!(kinds("a..b")[1], TokenKind::Punct(Punct::DotDot));
}

#[test]
fn literals() {
    assert_eq!(kinds("2_000")[0], TokenKind::Int(2000));
    assert_eq!(kinds("1s")[0], TokenKind::Duration(1_000_000));
    assert_eq!(kinds("500us")[0], TokenKind::Duration(500));
    assert_eq!(kinds("200ms")[0], TokenKind::Duration(200_000));
}

#[test]
fn tv_11_5_bad_unit() {
    assert_eq!(codes("200m"), [Code::BadLiteral]);
    assert_eq!(codes("5msx"), [Code::BadLiteral]);
    assert_eq!(codes("1__0"), [Code::BadLiteral]);
    assert_eq!(codes("10_"), [Code::BadLiteral]);
}

#[test]
fn int_max() {
    assert!(codes("2147483647").is_empty());
    assert_eq!(codes("2147483648"), [Code::LiteralTooLarge]);
}

#[test]
fn duration_max() {
    assert!(codes("9223372036854s").is_empty());
    assert_eq!(codes("9223372036855s"), [Code::LiteralTooLarge]);
    assert_eq!(codes("99999999999999999999999us"), [Code::LiteralTooLarge]);
}

#[test]
fn tv_11_3_non_ascii() {
    let l = lex(
        "const Térm = 200ms;   // a comment in any language is fine: 日本語",
        LexOptions::default(),
    );
    assert_eq!(l.diagnostics.len(), 1);
    assert_eq!(l.diagnostics[0].kind.code(), Code::NonAscii);
}

#[test]
fn byte_order_mark() {
    let src = "\u{feff}const A = 1;";
    let l = lex(src, LexOptions::default());
    assert_eq!(l.diagnostics[0].kind.code(), Code::NonAscii);
    assert!(l.diagnostics[0].render(src).contains("byte order mark"));
}

#[test]
fn multibyte_run_is_one_diagnostic() {
    assert_eq!(codes("const 日本語 = 1;"), [Code::NonAscii]);
}

#[test]
fn tv_11_25_unclosed() {
    assert_eq!(
        codes("const T = 1;\n/* rest\nconst S = 2;"),
        [Code::UnclosedComment]
    );
}

#[test]
fn nested_block_comment() {
    assert!(codes("/* a /* b */ c */").is_empty());
    assert_eq!(kinds("/* a /* b */ c */"), [TokenKind::Eof]);
}

#[test]
fn doc_comments() {
    let docs = |s: &str| {
        lex(s, LexOptions::default())
            .comments
            .iter()
            .map(|c| c.doc)
            .collect::<Vec<_>>()
    };
    assert_eq!(docs("/// d"), [true]);
    assert_eq!(docs("//// x"), [false]);
    assert_eq!(docs("// x"), [false]);
    assert_eq!(docs("/* x */"), [false]);
}

#[test]
fn reserved_and_contextual() {
    assert_eq!(kinds("tap")[0], TokenKind::Keyword(Keyword::Tap));
    assert_eq!(kinds("press")[0], TokenKind::LowerName);
    assert_eq!(kinds("_")[0], TokenKind::Underscore);
    assert_eq!(kinds("_x")[0], TokenKind::LowerName);
    assert_eq!(kinds("K0")[0], TokenKind::UpperName);
    assert_eq!(kinds("true")[0], TokenKind::Keyword(Keyword::True));
}

#[test]
fn unexpected_char() {
    assert_eq!(codes("$"), [Code::UnexpectedChar]);
    assert_eq!(codes("a ? b"), [Code::UnexpectedChar]);
}

#[test]
fn trivia_before() {
    let t = lex("f(a) g /* c */h", LexOptions::default()).tokens;
    let flags: Vec<bool> = t.iter().map(|t| t.trivia_before).collect();
    // f ( a ) g h Eof
    assert_eq!(&flags[..6], &[false, false, false, false, true, true]);
}

#[test]
fn ellipsis_option() {
    assert_eq!(codes("…"), [Code::NonAscii]);
    let l = lex("…", LexOptions { ellipsis: true });
    assert!(l.diagnostics.is_empty());
    assert_eq!(l.tokens[0].kind, TokenKind::Ellipsis);
}

#[test]
fn line_index_crlf_and_chars() {
    let src = "a\r\nb\n  é x";
    let li = LineIndex::new(src);
    assert_eq!(li.line_col(src.find('b').unwrap() as u32), (2, 1));
    assert_eq!(li.line_col(src.find('x').unwrap() as u32), (3, 5));
    assert_eq!(li.line_col(0), (1, 1));
}

#[test]
fn no_compound_assignment_tokens() {
    // `|=` stays for the scoped add; `+=`, `-=` and `&=` are two tokens.
    assert_eq!(
        kinds("+=")[..2],
        [TokenKind::Punct(Punct::Plus), TokenKind::Punct(Punct::Eq)]
    );
    assert_eq!(
        kinds("-=")[..2],
        [TokenKind::Punct(Punct::Minus), TokenKind::Punct(Punct::Eq)]
    );
    assert_eq!(
        kinds("&=")[..2],
        [TokenKind::Punct(Punct::Amp), TokenKind::Punct(Punct::Eq)]
    );
    assert_eq!(kinds("|=")[0], TokenKind::Punct(Punct::BarEq));
}
