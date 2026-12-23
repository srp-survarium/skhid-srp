package
{
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.text.TextField;
    import flash.text.TextFormat;
    import scaleform.clik.events.ButtonEvent;

    // One subpage of Graphics, sharing Apply and Cancel with the quality
    // controls. The 40 ordinary HUD texts alone never open a spare page.
    // An effect saved but not running (`restart`) is the Renderer's: the
    // Settings window's "Applies after restart." beside Apply.
    public class SrpExtraEffects
    {
        private static const TONE:String = "srp_tone_mapping";
        private static const BAKED:String = "srp_baked_ao";
        private static const HDR:String = "srp_hdr_output";
        private static const NAMES:Array = ["srp_sun_contact", "srp_specular_aa", BAKED,
            "srp_wide_bloom", "srp_smooth_reflections", TONE, HDR];
        private static const LABEL:uint = 0xD5DDD8;
        private static const BODY:uint = 0xB9C4C1;
        private static const PLUS:uint = 0xBBD294;
        private static const MINUS:uint = 0xE2B782;

        private var content:MovieClip;
        private var button:SetingsButton;
        private var panel:Sprite = new Sprite();
        private var ink:Shape = new Shape();
        private var mark:Shape = new Shape();
        private var rows:Array = [];
        private var navigation:Array = [];
        private var choices:Array = [];
        // The visible objects on entry. Null while back on the main page.
        private var hidden:Array;
        private var current:SrpEffectChoice;
        private var heading:TextField;
        private var title:TextField;
        private var detail:TextField;
        private var benefit:TextField;
        private var cost:TextField;
        private var plus:TextField;
        private var minus:TextField;
        // What the explained effect needs (SrpNeeds), under its cost.
        private var requirement:TextField;
        private var timing:TextField;
        private var notices:Array = [];
        private var restore:Function;
        // The unmet need of each effect that has one (SrpNeeds), by command.
        private var needs:Object = {};
        // Why the loaded map draws no baked occlusion (the exe's answer), null when it does. It comes
        // before a need: no quality row gives the map one.
        private var mapWithout:String;

        public function SrpExtraEffects(content:MovieClip, restore:Function)
        {
            this.content = content;
            this.restore = restore;
            button = new SetingsButton();
            button.name = "_srp_show_effects";
            button.focusable = true;
            button.toggle = false;
            button.autoSize = "none";
            button.alpha = 1;
            button.visible = false;
            button.addEventListener(ButtonEvent.CLICK, toggle);
            panel.name = "_srp_effects_page";
            panel.visible = false;
            panel.mouseEnabled = false;
            panel.addChild(ink);
            panel.addChild(mark);
            content.addChild(panel);
            content.addChild(button);
            heading = field("heading", LABEL, 18);
            title = field("title", LABEL, 18);
            detail = field("detail", BODY, 16);
            plus = field("plus", PLUS, 18);
            minus = field("minus", MINUS, 18);
            benefit = field("benefit", PLUS, 16);
            cost = field("cost", MINUS, 16);
            requirement = field("need", MINUS, 15);
            timing = field("timing", BODY, 15);
            for each (var name:String in NAMES)
            {
                var row:SrpEffectChoice = new SrpEffectChoice(name);
                row.focusRow = explain;
                rows.push(row);
                panel.addChild(row);
            }
        }

        private function field(key:String, color:uint, size:int):TextField
        {
            var format:TextFormat = SrpLanguage.noteFormat(content);
            format.color = color;
            format.size = size;
            format.leading = 2;
            var text:TextField = SrpLanguage.text(format, 280, 30);
            text.name = "_srp_effect_" + key;
            text.multiline = true;
            text.wordWrap = true;
            panel.addChild(text);
            return text;
        }

        public static function named(name:String):Boolean
        {
            return NAMES.indexOf(name) >= 0;
        }

        public function listen(handler:Function):void
        {
            for each (var row:SrpEffectChoice in rows) row.changed = handler;
        }

        public function place():void
        {
            // A new timeline frame owns its own children. Never restore
            // controls from a previous visit over a different tab.
            close();
            panel.visible = button.visible = false;
            navigation = [];
            current = null;
            content.setChildIndex(panel, content.numChildren - 1);
            content.setChildIndex(button, content.numChildren - 1);
        }

        // Seven hints, two navigation labels, Off, On and the application
        // timing for each option. Both sets use command order.
        // Query only clients that supply this complete extension. The game
        // answers inside each call, even on the first visit to Graphics.
        public function texts(values:Array):void
        {
            if (values.length < 2 * NAMES.length + 4) return;
            var ask:Boolean = navigation.length == 0;
            navigation = values.slice(NAMES.length, NAMES.length + 2);
            choices = values.slice(NAMES.length + 2, NAMES.length + 4);
            notices = values.slice(NAMES.length + 4, 2 * NAMES.length + 4);
            heading.text = navigation[0];
            for (var i:int = 0; i < rows.length; i++) rows[i].hint = values[i];
            if (ask)
            {
                for each (var row:SrpEffectChoice in rows) SrpExe.call(row.command, null);
            }
            refresh();
        }

        public function answer(values:Array):void
        {
            var name:String = values[0];
            var row:SrpEffectChoice = rows[NAMES.indexOf(name)];
            if (name == TONE || name == HDR) row.answer(values, values.slice(4));
            else row.answer(values, choices);
            // The loaded map has no bake, or a damaged one: the answer says which.
            if (name == BAKED)
            {
                mapWithout = values.length > 4 ? values[4] : null;
                showNeed(name);
            }
            refresh();
        }

        // An effect that needs a quality row's choice (SrpNeeds): `line` while unmet, else null.
        public function need(command:String, line:String):void
        {
            needs[command] = line;
            showNeed(command);
        }

        private function showNeed(command:String):void
        {
            var row:SrpEffectChoice = rows[NAMES.indexOf(command)];
            var line:String = command == BAKED && mapWithout != null ? mapWithout : needs[command];
            if (row.need == line) return;
            row.need = line;
            if (panel.visible) explain(current);
        }

        public function get pending():Boolean
        {
            for each (var row:SrpEffectChoice in rows) if (row.pending) return true;
            return false;
        }

        public function get restart():Boolean
        {
            for each (var row:SrpEffectChoice in rows) if (row.restart) return true;
            return false;
        }

        public function save():void
        {
            for each (var row:SrpEffectChoice in rows) row.save();
            refresh();
        }

        public function revert():void
        {
            for each (var row:SrpEffectChoice in rows) row.revert();
            refresh();
        }

        private function toggle(event:ButtonEvent):void
        {
            if (close() || !button.visible) return;
            hidden = [];
            refresh();
        }

        public function close():Boolean
        {
            if (hidden == null) return false;
            if (content.currentFrame == SrpVideoTab.VIDEO_FRAME)
            {
                for each (var item:DisplayObject in hidden)
                    if (item.parent == content) item.visible = true;
            }
            hidden = null;
            panel.visible = false;
            if (navigation.length) button.label = navigation[0];
            if (content.currentFrame == SrpVideoTab.VIDEO_FRAME) restore();
            return true;
        }

        // Renderer answers may refresh the normal controls while this page
        // is open. Retain their most recent visibility until Back or Esc.
        private function cover():void
        {
            for (var i:int = 0; i < content.numChildren; i++)
            {
                var child:DisplayObject = content.getChildAt(i);
                if (child == button || child == panel || !child.visible) continue;
                if (hidden.indexOf(child) < 0) hidden.push(child);
                child.visible = false;
            }
        }

        // The main page's controls keep their native x positions. Put the
        // effects button on the same baseline as Default and Optimal.
        public function layout():void
        {
            if (content.currentFrame != SrpVideoTab.VIDEO_FRAME) return;
            var left:DisplayObject = content["_select_monitor"];
            var right:DisplayObject = content["_overall_graphics"];
            var preset:DisplayObject = content["button_default_video"];
            if (!left || !right || !preset) return;
            panel.x = left.x;
            button.x = right.x;
            button.y = preset.y;
            button.width = right.width;
            button.height = preset.height;
            refresh();
        }

        // Leave the native page alone on an older client. With an effects
        // button use the pickers' own height for a common step. Anchor both
        // columns' bottom buttons, including after a repeated engine reply.
        private function roomForButton():void
        {
            var top:DisplayObject = content["_lighting_q"];
            if (!top || !button.y) return;
            var step:Number = top.height;
            var order:Array = ["_lighting_q", "_shadow_q", "_water_q", "_post_process", "_ao_q",
                "_particples_q", "_motion_blur", "_distance_detail", "_srp_occlusion",
                "_srp_render_scale", "_srp_perf_readout", "_srp_dxvk_low_latency"];
            var start:Number = Math.round(button.y - 5 - order.length * step);
            for (var i:int = 0; i < order.length; i++)
            {
                var control:DisplayObject = content.getChildByName(order[i]);
                if (control) control.y = start + step * i;
            }
        }

        public function refresh():void
        {
            var count:int = 0;
            var row:SrpEffectChoice;
            for each (row in rows) if (row.ready) count++;
            button.visible = content.currentFrame == SrpVideoTab.VIDEO_FRAME && navigation.length == 2 && count > 0;
            if (!button.visible)
            {
                close();
                return;
            }
            roomForButton();
            button.label = navigation[hidden == null ? 0 : 1];
            if (hidden == null) return;
            cover();
            panel.visible = true;
            var right:Number = button.x - panel.x;
            var width:Number = button.width;
            heading.y = title.y = 1;
            title.x = right;
            // Each row has the same centre-to-centre distance. Close up
            // the list when HDR is absent, using all the available height.
            var step:Number = Math.min(54, Math.floor((button.y - 46) / count));
            var top:Number = Math.round((button.y + 35 - step * (count - 1)) / 2) - 12;
            var first:SrpEffectChoice;
            for each (row in rows)
            {
                row.visible = row.ready;
                if (!row.visible) continue;
                if (first == null) first = row;
                row.y = top;
                top += step;
            }
            var mid:Number = Math.round((right + width) / 2);
            ink.graphics.clear();
            ink.graphics.beginFill(0x97A7A2, 0.3);
            ink.graphics.drawRect(0, 32, width, 1);
            ink.graphics.drawRect(right, 32, width, 1);
            ink.graphics.drawRect(mid, 0, 1, button.y + button.height);
            ink.graphics.drawRect(right, Math.round(button.y - 47), width, 1);
            ink.graphics.endFill();
            explain(current && current.ready ? current : first);
        }

        private function explain(row:SrpEffectChoice):void
        {
            if (!panel.visible || row == null) return;
            current = row;
            var text:Array = row.hint.split("\n");
            var right:Number = title.x;
            var width:Number = button.width;
            mark.graphics.clear();
            mark.graphics.beginFill(0x9EAE98, 0.12);
            mark.graphics.drawRect(-4, row.y - 7, width + 8, 38);
            mark.graphics.endFill();
            mark.graphics.beginFill(PLUS, 0.9);
            mark.graphics.drawRect(-5, row.y - 7, 2, 38);
            mark.graphics.endFill();
            title.text = row.picker.label;
            line(detail, right, rows[0].visible ? rows[0].y : 52, width, text[0]);
            line(timing, right, Math.round(button.y - 37), width, notices[rows.indexOf(row)]);
            var y:Number = detail.y + detail.height + 18;
            line(plus, right, y - 2, 19, "+");
            line(benefit, right + 22, y, width - 22, String(text[1]).replace(/^\+ /, ""));
            y += benefit.height + 14;
            line(minus, right, y - 2, 19, "-");
            line(cost, right + 22, y, width - 22, String(text[2]).replace(/^- /, ""));
            requirement.visible = row.need != null;
            if (requirement.visible) line(requirement, right, cost.y + cost.height + 14, width, row.need);
        }

        private static function line(field:TextField, x:Number, y:Number, width:Number, text:String):void
        {
            field.x = x;
            field.y = y;
            field.width = width;
            field.text = text;
            field.height = Math.ceil(field.textHeight) + 5;
        }
    }
}
