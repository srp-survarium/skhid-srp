package
{
    import flash.display.Graphics;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.events.Event;
    import flash.text.TextField;
    import scaleform.clik.events.IndexEvent;

    // The Controls tab's mouse acceleration (exe patch 112, docs/notes/mouse-options.md): "Mouse
    // acceleration" (srp_mouse_accel: the gain's rise per count per millisecond of the mouse's speed, 0
    // off) and "Acceleration limit" (srp_mouse_accel_limit: the most the gain reaches), each an
    // SrpMouseSlider; under them the curve (the speed across, 0 to SPEED counts/ms; the gain up, x1 to
    // x4), redrawn as either slider moves, and the exe's tip. The limit is greyed while the acceleration
    // is 0. A group of the right column under the lobby's keys (Settings.layoutControls), its first
    // label in the column's headings' look. Settings counts each slider's move as the tab's change.
    public class SrpAccel
    {
        // The curve's speeds across (counts/ms) and its gains up (to the limit's most).
        private static const SPEED:Number = 40;
        private static const MOST:Number = 4;
        private static const HEIGHT:Number = 40;
        private static const AXES:uint = 0x9C9E9D;
        private static const LINE:uint = 0xD8D8D8;
        // A greyed control's opacity (SrpMouseSlider's).
        private static const GREYED:Number = 0.45;

        public var rate:SrpMouseSlider;
        public var limit:SrpMouseSlider;
        private var content:MovieClip;
        private var curve:Shape;
        private var note:TextField;

        public function SrpAccel(content:MovieClip)
        {
            this.content = content;
            rate = new SrpMouseSlider(content, "srp_mouse_accel", 0.01, decimals);
            limit = new SrpMouseSlider(content, "srp_mouse_accel_limit", 0.05, SrpMouseSlider.times);
            curve = new Shape();
            content.addChild(curve);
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
            content.setChildIndex(curve, content.numChildren - 1);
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

        // The group at `x` (its first label's left edge, as `heading`'s), its first label's top at `top`, a
        // slider under the other as the left column's (`gap` from a bottom to the next label's top,
        // `sliderTop` a slider's label above its place); the curve under the track, the tip under it.
        public function layout(heading:TextField, x:Number, top:Number, gap:Number, sliderTop:Number):void
        {
            SrpLanguage.restyle(rate.slider.textField, heading);
            rate.slider.x = limit.slider.x = x - rate.slider.textField.x;
            rate.slider.y = top + sliderTop;
            limit.slider.y = rate.slider.getBounds(content).bottom + gap + sliderTop;
            var track:Number = limit.slider.slider.x;
            curve.x = limit.slider.x + track;
            curve.y = limit.slider.getBounds(content).bottom + gap + 2;
            note.x = x;
            note.y = curve.y + HEIGHT + gap;
            note.width = limit.slider.textFieldValue.x + limit.slider.textFieldValue.width - limit.slider.textField.x;
            note.height = note.textHeight + 4;
            draw();
        }

        private function changed(event:Event = null):void
        {
            limit.greyed = rate.slider.selectedIndex <= 0;
            draw();
            shown();
        }

        // The gain over the speed: x1 at rest, rising by the rate, flat at the limit.
        private function draw():void
        {
            var width:Number = limit.slider.textFieldValue.x - limit.slider.slider.x - 8;
            var g:Graphics = curve.graphics;
            g.clear();
            g.lineStyle(1, AXES, 0.6);
            g.moveTo(0, 0);
            g.lineTo(0, HEIGHT);
            g.lineTo(width, HEIGHT);
            var a:Number = rate.slider.selectedIndex;
            var most:Number = limit.slider.selectedIndex;
            var gainY:Function = function(gain:Number):Number { return HEIGHT * (1 - (gain - 1) / (MOST - 1)); };
            g.lineStyle(2, LINE, 1);
            g.moveTo(0, HEIGHT);
            var knee:Number = a > 0 ? (most - 1) / a : SPEED;
            if (knee < SPEED)
            {
                g.lineTo(width * knee / SPEED, gainY(most));
                g.lineTo(width, gainY(most));
            }
            else
            {
                g.lineTo(width, gainY(1 + a * SPEED));
            }
            curve.alpha = a > 0 ? 1 : GREYED;
        }

        // Shown on the controls frame once both answers came.
        private function shown():void
        {
            curve.visible = note.visible = rate.visible && limit.visible;
        }

        // "0.05": the rate with two decimals.
        public static function decimals(value:Number):String
        {
            return value.toFixed(2);
        }
    }
}
