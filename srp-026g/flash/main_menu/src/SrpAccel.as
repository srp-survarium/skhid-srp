package
{
    import flash.display.DisplayObject;
    import flash.display.Graphics;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.events.Event;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import flash.text.TextFieldAutoSize;
    import flash.text.TextFormat;
    import scaleform.clik.controls.ToolTip;
    import scaleform.clik.events.IndexEvent;

    // The Controls tab's mouse acceleration (exe patch 112, docs/notes/mouse-options.md): "Mouse
    // acceleration" (srp_mouse_accel: the gain's rise per count per millisecond of the mouse's speed, 0
    // off), "Acceleration start" (srp_mouse_accel_start: the speed below which there is none, counts/ms)
    // and "Acceleration limit" (srp_mouse_accel_limit: the most the gain reaches), each an SrpMouseSlider;
    // under them the curve in a hairline frame as wide as a slider (its track to its value's box): the speed
    // across, 0 to SPEED counts/ms, the gain up, x1 to x4, no axis labels, a tick on the speed axis at the
    // start, the limit's value over the flat part in the value's own text; redrawn as any slider moves and
    // faded while the acceleration is 0. The exe's tip is the heading's hover tip (the Graphics rows' hint:
    // SrvProfileTipRenderer). The start and the limit are greyed while the acceleration is 0. A group of the
    // right column under the lobby's keys (Settings.layoutControls), its first label in the column's
    // headings' look. Settings counts each slider's move as the tab's change.
    public class SrpAccel
    {
        // The curve's speeds across (counts/ms) and its gains up (to the limit's most); the frame's height,
        // the room inside it, the start's tick.
        private static const SPEED:Number = 40;
        private static const MOST:Number = 4;
        private static const HEIGHT:Number = 36;
        private static const PAD:Number = 5;
        private static const TICK:Number = 3;
        // The labels' grey (the notes', SrpLanguage.noteFormat) for the frame and the axes, faint; the curve in
        // the sliders' thumbs' gold (their bitmap's).
        private static const INK:uint = 0x9C9E9D;
        private static const ACCENT:uint = 0xD7A13A;
        // A greyed control's opacity (SrpMouseSlider's).
        private static const GREYED:Number = 0.45;

        public var rate:SrpMouseSlider;
        public var start:SrpMouseSlider;
        public var limit:SrpMouseSlider;
        // The three, top to bottom.
        private var sliders:Array;
        private var content:MovieClip;
        private var curve:Shape;
        // The limit's value over the flat part ("x2.00").
        private var flat:TextField;
        // The heading's hover tip, over its label.
        private var tip:ToolTip;

        public function SrpAccel(content:MovieClip)
        {
            this.content = content;
            rate = new SrpMouseSlider(content, "srp_mouse_accel", 0.01, decimals);
            start = new SrpMouseSlider(content, "srp_mouse_accel_start", 0.5, tenths);
            start.slider.typedStep = 0.1;
            limit = new SrpMouseSlider(content, "srp_mouse_accel_limit", 0.05, SrpMouseSlider.times);
            sliders = [rate, start, limit];
            curve = new Shape();
            content.addChild(curve);
            var value:TextField = limit.slider.textFieldValue;
            flat = new TextField();
            flat.embedFonts = value.embedFonts;
            flat.defaultTextFormat = value.getTextFormat();
            flat.autoSize = TextFieldAutoSize.LEFT;
            flat.selectable = false;
            flat.mouseEnabled = false;
            flat.alpha = 0.8;
            content.addChild(flat);
            tip = new ToolTip();
            tip.name = "_srp_mouse_accel_tip";
            content.addChild(tip);
            for each (var slider:SrvOptionSlider in controls)
            {
                slider.addEventListener(IndexEvent.INDEX_CHANGE, changed);
            }
            shown();
        }

        // The three sliders, Settings' changes of the tab.
        public function get controls():Array
        {
            return [rate.slider, start.slider, limit.slider];
        }

        public function owns(name:String):Boolean
        {
            return named(name) != null;
        }

        private function named(name:String):SrpMouseSlider
        {
            for each (var one:SrpMouseSlider in sliders)
            {
                if (one.name == name)
                {
                    return one;
                }
            }
            return null;
        }

        // On every bind of a tab (create_content): on top of the tab, the exe asked on the controls frame.
        public function place():void
        {
            for each (var one:SrpMouseSlider in sliders)
            {
                one.place();
            }
            for each (var part:DisplayObject in [curve, flat, tip])
            {
                content.setChildIndex(part, content.numChildren - 1);
            }
            shown();
        }

        // The exe's answer to one of them (root.srp_slider_option); the acceleration's brings the tip.
        public function answer(values:Array):void
        {
            named(values[0]).answer(values);
            if (values[0] == rate.name && rate.tip != "")
            {
                SrpRendererChoice.hint(tip, rate.tip);
            }
            changed();
        }

        public function pending(control:Object):Boolean
        {
            for each (var one:SrpMouseSlider in sliders)
            {
                if (one.slider == control)
                {
                    return one.pending;
                }
            }
            return false;
        }

        // Apply: each saved when it is pending.
        public function save():void
        {
            for each (var one:SrpMouseSlider in sliders)
            {
                one.save();
            }
        }

        // Cancel: the saved values.
        public function revert():void
        {
            for each (var one:SrpMouseSlider in sliders)
            {
                one.revert();
            }
            changed();
        }

        // The tab's Default settings: the defaults (off, from rest, x2.00), for Apply.
        public function toDefault():void
        {
            for each (var one:SrpMouseSlider in sliders)
            {
                one.toDefault();
            }
            changed();
        }

        // Whether the group is on the tab (every answer came).
        public function get visible():Boolean
        {
            return rate.visible && start.visible && limit.visible;
        }

        // The group at `x` (its first label's left edge, as `heading`'s), its first label's top at `top`, each
        // slider `gap` under the one above (a slider's label `sliderTop` above its place), the curve's frame
        // under the last as wide as a slider. Its bottom.
        public function layout(heading:TextField, x:Number, top:Number, gap:Number, sliderTop:Number):Number
        {
            SrpLanguage.restyle(rate.slider.textField, heading);
            var y:Number = top;
            for each (var one:SrpMouseSlider in sliders)
            {
                one.slider.x = x - rate.slider.textField.x;
                one.slider.y = y + sliderTop;
                y = one.slider.getBounds(content).bottom + gap;
            }
            var label:TextField = rate.slider.textField;
            var labelBox:Rectangle = label.getBounds(content);
            tip.x = labelBox.x;
            tip.y = labelBox.y;
            var g:Graphics = tip.graphics;
            g.clear();
            g.beginFill(0x000000, 0);
            g.drawRect(0, 0, Math.ceil(label.textWidth) + 6, labelBox.height);
            g.endFill();
            curve.x = Math.round(limit.slider.x + limit.slider.slider.x);
            curve.y = Math.round(y + gap);
            draw();
            return curve.y + HEIGHT;
        }

        private function changed(event:Event = null):void
        {
            var off:Boolean = rate.slider.selectedIndex <= 0;
            start.greyed = off;
            limit.greyed = off;
            shown();
        }

        // The frame's width: a slider's, its track's left to its value box's right.
        private function get across():Number
        {
            var value:Rectangle = limit.slider.textFieldValue.getBounds(limit.slider);
            return Math.round(value.right - limit.slider.slider.x);
        }

        // The frame, the axes inside its padding and the gain over the speed: x1 at rest up to the start (its
        // tick on the speed axis), rising by the rate from there, flat at the limit (its value over the flat
        // part when the curve reaches it).
        private function draw():void
        {
            var width:Number = across;
            var g:Graphics = curve.graphics;
            g.clear();
            g.lineStyle(1, INK, 0.2, true);
            g.drawRect(0.5, 0.5, width - 1, HEIGHT - 1);
            var left:Number = PAD, right:Number = width - PAD, top:Number = PAD, bottom:Number = HEIGHT - PAD;
            g.lineStyle(1, INK, 0.45, true);
            g.moveTo(left, top);
            g.lineTo(left, bottom);
            g.lineTo(right, bottom);
            var a:Number = rate.slider.selectedIndex;
            var from:Number = start.slider.selectedIndex;
            var most:Number = limit.slider.selectedIndex;
            var atSpeed:Function = function(speed:Number):Number {
                return left + (right - left) * Math.min(speed, SPEED) / SPEED;
            };
            var atGain:Function = function(gain:Number):Number {
                return bottom - (bottom - top) * (gain - 1) / (MOST - 1);
            };
            if (from > 0)
            {
                g.moveTo(atSpeed(from), bottom);
                g.lineTo(atSpeed(from), bottom - TICK);
            }
            var knee:Number = a > 0 ? from + (most - 1) / a : SPEED;
            g.lineStyle(1.5, ACCENT, 1);
            g.moveTo(left, bottom);
            g.lineTo(atSpeed(from), bottom);
            if (knee < SPEED)
            {
                g.lineTo(atSpeed(knee), atGain(most));
                g.lineTo(right, atGain(most));
            }
            else
            {
                g.lineTo(right, atGain(1 + a * Math.max(0, SPEED - from)));
            }
            curve.alpha = a > 0 ? 1 : GREYED;
            flat.text = SrpMouseSlider.times(most);
            flat.x = curve.x + right - flat.width;
            // over the flat line, or under it where the line is at the frame's top
            var flatY:Number = atGain(most);
            flat.y = curve.y + (flatY - flat.height >= 0 ? flatY - flat.height + 2 : flatY + 1);
            flat.visible = visible && a > 0 && knee < SPEED;
        }

        // Shown on the controls frame once every answer came, drawn at their values.
        private function shown():void
        {
            curve.visible = tip.visible = visible;
            draw();
        }

        // "0.05": the rate with two decimals.
        public static function decimals(value:Number):String
        {
            return value.toFixed(2);
        }

        // "2.5": the start with one.
        public static function tenths(value:Number):String
        {
            return value.toFixed(1);
        }
    }
}
