use super::ShownText;

#[test]
fn a_text_is_as_long_as_its_longest_form_is_when_shown() {
    for (written, letters) in [
        ("", 0),
        ("Ring the bell.", 14),
        ("Дзвоніть.", 9),
        // A number has two digits, whatever its name.
        ("{n:watch} men", 6),
        ("{n:watch} + {n:herd}", 7),
        ("One man.|{n:watch} men.", 8),
        ("One jar.|{left:find_jars} jars left.", 13),
        ("{now:jars} jar.|{now:jars} jars.", 8),
        // Neither a mark nor the backslash before a bar is shown.
        ("You are late.{#one}", 13),
        ("One jar.|{now:jars} jars.{#polite}", 8),
        (r"Left \| right", 12),
        (r"C:\ left", 8),
    ] {
        assert_eq!(
            ShownText::read(written).unwrap().letters(),
            letters,
            "{written}"
        );
    }
}

#[test]
fn a_text_that_cannot_be_shown_is_told_in_words() {
    const BRACES: &str = "a brace that is not closed, or something in braces that the language does not have: it has {n:group}, {now:name}, {left:task} and, at the end of the line, a mark {#word}";
    const NO_NUMBER: &str = r"a bar parts the forms of a line with a number, and this line has none (a bar that is shown is written \\|)";
    const ONE_NUMBER: &str = "the form for more says the number that can change, once, and no other: a second one would need forms of its own";
    let not_two = |forms: usize| {
        format!(
            "a line with a number has two English forms, for one and for more, with a bar between them: this one has {forms}"
        )
    };
    for (written, told) in [
        ("{n:watch men", BRACES.to_owned()),
        ("n:watch} men", BRACES.to_owned()),
        ("{watch} men", BRACES.to_owned()),
        ("{all:watch} men", BRACES.to_owned()),
        ("{n:Watch} men", BRACES.to_owned()),
        ("{#one} You are late.", BRACES.to_owned()),
        ("You are late.{#One}", BRACES.to_owned()),
        ("Left | right", NO_NUMBER.to_owned()),
        ("{now:jars} jars", not_two(1)),
        ("One jar.|{left:jars} jars.|{left:jars} jars.", not_two(3)),
        ("One man.|{n:watch} men.|{n:watch} men.", not_two(3)),
        ("One jar.|{now:jars} of {now:sacks}.", ONE_NUMBER.to_owned()),
        ("One of {n:herd}.|{now:jars} jars.", ONE_NUMBER.to_owned()),
        ("{now:jars} jar.|Many jars.", ONE_NUMBER.to_owned()),
    ] {
        let why = ShownText::read(written).unwrap_err();
        assert_eq!(why.to_string(), told, "{written}");
    }
}
