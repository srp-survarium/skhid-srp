package
{
    import flash.display.DisplayObject;
    import flash.display.Graphics;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.events.Event;
    import flash.text.TextField;
    import flash.text.TextFormat;
    import scaleform.clik.events.IndexEvent;

    // The Controls tab's mouse acceleration (exe patch 112, docs/notes/mouse-options.md): "Mouse
    // acceleration" (srp_mouse_accel: the gain's rise per count per millisecond of the mouse's speed, 0
    // off) and "Acceleration limit" (srp_mouse_accel_limit: the most the gain reaches), each an
    // SrpMouseSlider; under them the curve (the speed across, 0 to SPEED counts/ms; the gain up, x1 to x4;
    // no axis labels, the limit's value over the curve's flat part), redrawn as either slider moves and
    // faded while the acceleration is 0, then the exe's tip. The limit is greyed while the acceleration is
    // 0. A group of the right column under the lobby's keys (Settings.layoutControls), its first label in
    // the column's headings' look. Settings counts each slider's move as the tab's change.
    public class SrpAccel
    {
        // The curve's speeds across (counts/ms) and its gains up (to the limit's most), its height.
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
        // The limit's value over the flat part ("x2.00").
        private var flat:TextField;
        private var note:TextField;

        public function SrpAccel(content:MovieClip)
        {
            this.content = content;
            rate = new SrpMouseSlider(content, "srp_mouse_accel", 0.01, decimals);
            limit = new SrpMouseSlider(content, "srp_mouse_accel_limit", 0.05, SrpMouseSlider.times);
            curve = new Shape();
            content.addChild(curve);
            var format:TextFormat = SrpLanguage.noteFormat(content);
            note = SrpLanguage.text(format, 280, 20);
            note.wordWrap = true;
            note.multiline = true;
            note.alpha = 0.7;
            content.addChild(note);
            format.size = Math.round(Number(format.size) * 0.8);
            flat = SrpLanguage.text(format, 60, 16);
            flat.alpha = 0.7;
            content.addChild(flat);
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
            for each (var part:DisplayObject in [curve, flat, note])
            {
                content.setChildIndex(part, content.numChildren - 1);
            }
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

        // The group at `x` (its first label's left edge, as `heading`'s), its first label's top at `top`, each
        // part `gap` under the one above (a slider's label `sliderTop` above its place): the two sliders, the
        // curve under the limit's track, the tip. Its bottom.
        public function layout(heading:TextField, x:Number, top:Number, gap:Number, sliderTop:Number):Number
        {
            SrpLanguage.restyle(rate.slider.textField, heading);
            rate.slider.x = limit.slider.x = x - rate.slider.textField.x;
            rate.slider.y = top + sliderTop;
            limit.slider.y = rate.slider.getBounds(content).bottom + gap + sliderTop;
            curve.x = limit.slider.x + limit.slider.slider.x;
            curve.y = limit.slider.getBounds(content).bottom + gap;
            note.x = x;
            note.y = curve.y + HEIGHT + gap;
            note.width = limit.slider.textFieldValue.x + limit.slider.textFieldValue.width - limit.slider.textField.x;
            note.height = note.textHeight + 4;
            draw();
            return note.y + note.height;
        }

        private function changed(event:Event = null):void
        {
            limit.greyed = rate.slider.selectedIndex <= 0;
            shown();
        }

        // The curve's width: the limit's track, short of its value.
        private function get across():Number
        {
            return limit.slider.textFieldValue.x - limit.slider.slider.x - 8;
        }

        // The gain over the speed: x1 at rest, rising by the rate, flat at the limit (its value over the flat
        // part when the curve reaches it).
        private function draw():void
        {
            var width:Number = across;
            var g:Graphics = curve.graphics;
            g.clear();
            g.lineStyle(1, AXES, 0.6);
            g.moveTo(0, 0);
            g.lineTo(0, HEIGHT);
            g.lineTo(width, HEIGHT);
            var a:Number = rate.slider.selectedIndex;
            var most:Number = limit.slider.selectedIndex;
            var flatY:Number = HEIGHT * (1 - (most - 1) / (MOST - 1));
            var knee:Number = a > 0 ? (most - 1) / a : SPEED;
            g.lineStyle(2, LINE, 1);
            g.moveTo(0, HEIGHT);
            if (knee < SPEED)
            {
                g.lineTo(width * knee / SPEED, flatY);
                g.lineTo(width, flatY);
            }
            else
            {
                g.lineTo(width, HEIGHT * (1 - a * SPEED / (MOST - 1)));
            }
            curve.alpha = a > 0 ? 1 : GREYED;
            flat.text = SrpMouseSlider.times(most);
            flat.width = flat.textWidth + 6;
            flat.height = flat.textHeight + 4;
            flat.x = curve.x + width - flat.width;
            // over the flat line, or under it where the line is at the curve's top
            flat.y = curve.y + (flatY >= flat.height ? flatY - flat.height : flatY + 2);
            flat.visible = visible && a > 0 && knee < SPEED;
        }

        // Shown on the controls frame once both answers came, drawn at their values.
        private function shown():void
        {
            curve.visible = note.visible = visible;
            draw();
        }

        // "0.05": the rate with two decimals.
        public static function decimals(value:Number):String
        {
            return value.toFixed(2);
        }
    }
}
