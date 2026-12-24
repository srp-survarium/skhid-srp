package survarium.rooms
{
    import flash.text.TextField;

    // Puts one-line texts on their rows by what is seen of them, their capital letters and digits,
    // not by the fields round them: a field has more room over its letters than under them, and the
    // more the bigger they are. A text is placed once its size is fitted.
    public class Letters
    {
        // Of the window's font (Calibri Bold, its own tables), in shares of its size: from a line's
        // top to the foot its letters stand on, and a capital's height.
        private static const TOP_TO_FOOT:Number = 0.952;
        private static const CAPITAL:Number = 0.635;
        // From a field's top to its first line's.
        private static const GUTTER:Number = 2;

        // The middle of its capitals on `middle`.
        internal static function onMiddle(field:TextField, middle:Number):void
        {
            field.y += middle - middleOf(field);
        }

        // Its letters on `foot`, as those of a text of another size beside it (footOf).
        internal static function onFoot(field:TextField, foot:Number):void
        {
            field.y += foot - footOf(field);
        }

        internal static function middleOf(field:TextField):Number
        {
            return footOf(field) - CAPITAL * sizeOf(field) / 2;
        }

        internal static function footOf(field:TextField):Number
        {
            return field.y + GUTTER + TOP_TO_FOOT * sizeOf(field);
        }

        private static function sizeOf(field:TextField):Number
        {
            return Number((field.text != "" ? field.getTextFormat() : field.defaultTextFormat).size);
        }
    }
}
