package
{
    import flash.display.MovieClip;

    // The Controls tab's "Key hold time" slider (exe patch 258, docs/notes/quick-slots.md "Tap and
    // hold"; the owner, 2026-11-29: "a slider which tells how long held button takes"): how long a
    // key with a hold binding stays down before its hold fires, in seconds, in the Bindings window beside
    // the keys it is about (SrpKeysWindow, which holds the slider). The exe owns the value and keeps it in
    // user.cfg (srp_hold_time): it answers ExternalInterface.call(NAME[, hundredths]) with
    // root.srp_slider_option(NAME, label, saved, least, most, default), all in hundredths of a
    // second (20 to 100; 40 the default), setting the position first. The slider snaps to the exe's
    // positions, 0.05 s apart, a typed value too (OptionSlider's field, as the tab's other sliders). Settings owns it as the
    // tab's other sliders: a move is a pending change of the tab (Apply saves it, Cancel or leaving
    // without Apply puts the saved value back; the tab's Default settings shows the default), shown on
    // the controls frame once the exe has answered.
    public class SrpHoldTime
    {
        public static const NAME:String = "srp_hold_time";
        private static const FRAME:int = SrpCheckOption.CONTROLS_FRAME;
        // The slider's step in seconds: the exe's positions are 5 hundredths apart.
        private static const STEP:Number = 0.05;

        public var slider:SrvOptionSlider;
        private var content:MovieClip;
        // The saved hundredths of a second; -1 until the exe answers.
        private var saved:int = -1;
        // The exe's default, in seconds.
        private var byDefault:Number = 0;

        public function SrpHoldTime(content:MovieClip)
        {
            this.content = content;
            slider = new SrvOptionSlider();
            slider.name = "_" + NAME;
            slider.editable = true;
            slider.spanLabel();
            slider.typedStep = STEP;
            slider.visible = false;
        }

        // On every bind of a tab (create_content): the exe asked on the controls frame.
        public function place():void
        {
            shown();
            if (content.currentFrame == FRAME)
            {
                SrpExe.call(NAME, null);
            }
        }

        // The exe's answer (root.srp_slider_option): its name, label, the saved hundredths, the range
        // and the default.
        public function answer(values:Array):void
        {
            if (values.length < 6 || values[0] != NAME || !(int(values[3]) > 0) || !(int(values[4]) >= int(values[3])))
            {
                return;
            }
            slider.label = values[1];
            slider.dataProvider = {minimum: int(values[3]) / 100, maximum: int(values[4]) / 100, snapInterval: STEP};
            byDefault = int(values[5]) / 100;
            slider.defaultValue = byDefault;
            saved = int(values[2]);
            revert();
            shown();
        }

        // Whether the slider is on the tab (the exe answered): Settings lays the buttons out under it.
        public function get visible():Boolean
        {
            return slider.visible;
        }

        // The slider is not the saved value: a change for Apply.
        public function get pending():Boolean
        {
            return saved > 0 && hundredths() != saved;
        }

        // Apply: the value saved (the exe sets it, writes user.cfg and answers).
        public function save():void
        {
            if (!pending)
            {
                return;
            }
            saved = hundredths();
            SrpExe.call(NAME, String(saved));
        }

        // The tab's Default settings: the exe's default shown, a change for Apply as any move is.
        public function toDefault():void
        {
            if (saved > 0 && byDefault > 0)
            {
                slider.selectedIndex = byDefault;
            }
        }

        // Cancel: the saved value.
        public function revert():void
        {
            if (saved > 0)
            {
                slider.selectedIndex = saved / 100;
            }
        }

        private function hundredths():int
        {
            return Math.round(slider.selectedIndex * 100);
        }

        private function shown():void
        {
            slider.visible = content.currentFrame == FRAME && saved > 0;
            // Scaleform leaves a script-created control fully transparent.
            slider.alpha = 1;
        }
    }
}
