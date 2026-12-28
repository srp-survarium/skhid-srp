use mission::Text;

use super::letters;

#[test]
fn a_text_is_as_long_as_its_longest_form_is_when_shown() {
    for (written, most) in [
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
        assert_eq!(letters(&Text::read(written).unwrap()), most, "{written}");
    }
}
