package
{
    import flash.display.MovieClip;
    import flash.events.Event;
    import flash.text.TextField;
    import scaleform.clik.events.IndexEvent;

    // The Controls tab's mouse acceleration (exe patch 112, docs/notes/mouse-options.md): "Mouse
    // acceleration" (srp_mouse_accel: the gain's rise per count per millisecond of the mouse's speed, 0
    // off) and "Acceleration limit" (srp_mouse_accel_limit: the most the gain reaches), each an
    // SrpMouseSlider, and the exe's tip under them. The limit is greyed while the acceleration is 0. A
    // group of the right column (Settings.layoutControls), its first label in the column's headings' look.
    // Settings counts each slider's move as the tab's change.
    public class SrpAccel
    {
        public var rate:SrpMouseSlider;
        public var limit:SrpMouseSlider;
        private var content:MovieClip;
        private var note:TextField;

        public function SrpAccel(content:MovieClip)
        {
            this.content = content;
            rate = new SrpMouseSlider(content, "srp_mouse_accel", 0.01, decimals);
            limit = new SrpMouseSlider(content, "srp_mouse_accel_limit", 0.05, SrpMouseSlider.times);
            note = SrpLanguage.text(SrpLanguage.noteFormat(content), 280, 20);
            note.wordWrap = true;
            note.multiline = true;
            note.alpha = 0.7;
            content.addChild(note);
            for each (var slider:SrvOptionSlider in controls)
            {
                slider.addEventListener(IndexEvent.INDEX_CHANGE, changed);
            }
            shown();
        }

        // The two sliders, Settings' changes of the tab.
        public function get controls():Array
        {
            return [rate.slider, limit.slider];
        }

        public function owns(name:String):Boolean
        {
            return name == rate.name || name == limit.name;
        }

        // On every bind of a tab (create_content): on top of the tab, the exe asked on the controls frame.
        public function place():void
        {
            rate.place();
            limit.place();
            content.setChildIndex(note, content.numChildren - 1);
            shown();
        }

        // The exe's answer to either (root.srp_slider_option); the acceleration's brings the tip.
        public function answer(values:Array):void
        {
            if (values[0] == rate.name)
            {
                rate.answer(values);
                note.text = rate.tip;
            }
            else
            {
                limit.answer(values);
            }
            changed();
        }

        public function pending(control:Object):Boolean
        {
            return control == rate.slider ? rate.pending : limit.pending;
        }

        // Apply: both saved (each only when it is pending).
        public function save():void
        {
            rate.save();
            limit.save();
        }

        // Cancel: the saved values.
        public function revert():void
        {
            rate.revert();
            limit.revert();
            changed();
        }

        // The tab's Default settings: both defaults (off, x2.00), for Apply.
        public function toDefault():void
        {
            rate.toDefault();
            limit.toDefault();
            changed();
        }

        // Whether the group is on the tab (both answers came).
        public function get visible():Boolean
        {
            return rate.visible && limit.visible;
        }

        // The group at `x` (its first label's left edge, as `heading`'s), its first label's top at `top`, a
        // slider under the other as the left column's (`gap` from a bottom to the next label's top,
        // `sliderTop` a slider's label above its place), the tip under them. Its bottom.
        public function layout(heading:TextField, x:Number, top:Number, gap:Number, sliderTop:Number):Number
        {
            SrpLanguage.restyle(rate.slider.textField, heading);
            rate.slider.x = limit.slider.x = x - rate.slider.textField.x;
            rate.slider.y = top + sliderTop;
            limit.slider.y = rate.slider.getBounds(content).bottom + gap + sliderTop;
            note.x = x;
            note.y = limit.slider.getBounds(content).bottom + gap;
            note.width = limit.slider.textFieldValue.x + limit.slider.textFieldValue.width - limit.slider.textField.x;
            note.height = note.textHeight + 4;
            return note.y + note.height;
        }

        private function changed(event:Event = null):void
        {
            limit.greyed = rate.slider.selectedIndex <= 0;
            shown();
        }

        private function shown():void
        {
            note.visible = visible;
        }

        // "0.05": the rate with two decimals.
        public static function decimals(value:Number):String
        {
            return value.toFixed(2);
        }
    }
}
