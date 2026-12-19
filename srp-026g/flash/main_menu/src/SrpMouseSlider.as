package
{
    import flash.display.MovieClip;

    // One of exe patch 112's sliders on the Controls tab (docs/notes/mouse-options.md): "Aim
    // sensitivity" (srp_mouse_aim), "Scope sensitivity" (srp_mouse_scope), "Mouse acceleration" and
    // "Acceleration limit" (SrpAccel's). The exe owns the value and keeps it in user.cfg: it answers
    // ExternalInterface.call(name[, hundredths]) with root.srp_slider_option(name, label, saved, least,
    // most, default), all in hundredths, setting the value first. The stock slider, its value typed or
    // dragged (OptionSlider's editable field), shown by `format`. Settings owns it as the tab's other
    // sliders: a move is a pending change of the tab (Apply saves it, Cancel or leaving without Apply puts
    // the saved value back; the tab's Default settings shows the default, for Apply). A script-added
    // child of the tab content, shown on the controls frame once the exe has answered.
    public class SrpMouseSlider
    {
        private static const FRAME:int = SrpCheckOption.CONTROLS_FRAME;
        // A greyed slider's opacity, as a disabled stock control's (SrpMouseVertical's).
        private static const GREYED:Number = 0.45;

        public var name:String;
        public var slider:SrvOptionSlider;
        // The exe's tip of it ("" for none).
        public var tip:String = "";
        private var content:MovieClip;
        // The drag's step.
        private var step:Number;
        // The saved hundredths; -1 until the exe answers.
        private var saved:int = -1;
        // The exe's default, in hundredths.
        private var byDefault:int = 0;
        // Greyed and inactive (the limit while the acceleration is 0).
        private var off:Boolean = false;

        public function SrpMouseSlider(content:MovieClip, name:String, step:Number, format:Function)
        {
            this.content = content;
            this.name = name;
            this.step = step;
            slider = new SrvOptionSlider();
            slider.name = "_" + name;
            slider.format = format;
            slider.editable = true;
            slider.visible = false;
            content.addChild(slider);
        }

        // On every bind of a tab (create_content): on top of the tab, the exe asked on the controls frame.
        public function place():void
        {
            content.setChildIndex(slider, content.numChildren - 1);
            shown();
            if (content.currentFrame == FRAME)
            {
                SrpExe.call(name, null);
            }
        }

        // The exe's answer (root.srp_slider_option): its name, label, the saved hundredths, the range and
        // the default, and a tip for some.
        public function answer(values:Array):void
        {
            if (values.length < 6 || values[0] != name || !(int(values[4]) > int(values[3])))
            {
                return;
            }
            tip = values.length > 6 ? values[6] : "";
            slider.label = values[1];
            slider.dataProvider = {minimum: int(values[3]) / 100, maximum: int(values[4]) / 100, snapInterval: step};
            byDefault = int(values[5]);
            saved = int(values[2]);
            revert();
            shown();
        }

        // Whether the slider is on the tab (the exe answered): Settings lays the rows under it out.
        public function get visible():Boolean
        {
            return slider.visible;
        }

        // The slider is not the saved value: a change for Apply.
        public function get pending():Boolean
        {
            return saved >= 0 && hundredths() != saved;
        }

        // Apply: the value saved (the exe sets it, writes user.cfg and answers).
        public function save():void
        {
            if (!pending)
            {
                return;
            }
            saved = hundredths();
            SrpExe.call(name, String(saved));
        }

        // Cancel: the saved value.
        public function revert():void
        {
            if (saved >= 0)
            {
                show(saved);
            }
        }

        // The tab's Default settings: the exe's default shown, a change for Apply as any move is.
        public function toDefault():void
        {
            if (saved >= 0)
            {
                show(byDefault);
            }
        }

        // A value in hundredths shown, the thumb drawn now (a disabled slider draws no later).
        private function show(n:int):void
        {
            var on:Boolean = slider.slider.enabled;
            slider.slider.enabled = true;
            slider.selectedIndex = n / 100;
            slider.slider.validateNow();
            slider.slider.enabled = on;
        }

        // Greyed and inactive, or not: no drag and no typing while greyed.
        public function set greyed(value:Boolean):void
        {
            off = value;
            slider.slider.enabled = !value;
            slider.mouseChildren = !value;
            shown();
        }

        private function hundredths():int
        {
            return Math.round(slider.selectedIndex * 100);
        }

        private function shown():void
        {
            slider.visible = content.currentFrame == FRAME && saved >= 0;
            // Scaleform leaves a script-created control fully transparent.
            slider.alpha = off ? GREYED : 1;
        }

        // "x1.25": a multiplier with two decimals.
        public static function times(value:Number):String
        {
            return "x" + value.toFixed(2);
        }
    }
}
