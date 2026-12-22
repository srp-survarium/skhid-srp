package
{
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.FocusEvent;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import flash.text.TextFormat;
    import scaleform.clik.data.DataProvider;
    import scaleform.clik.events.IndexEvent;

    // One quality-style selector. An indexed choice supplies its own values.
    // The switches get their localized Off / On from the page.
    public class SrpEffectChoice extends Sprite
    {
        public var picker:OptionStepperCyclic;
        public var command:String;
        public var hint:String;
        public var focusRow:Function;
        public var changed:Function;

        private var labels:Array = [];
        private var saved:String;
        private var running:String;
        // What the effect needs from a quality row (SrpNeeds), null while it has it.
        private var _need:String;

        public function SrpEffectChoice(command:String)
        {
            this.command = command;
            name = command + "_row";
            picker = new OptionStepperCyclic();
            picker.name = "_" + command;
            picker.enableInitCallback = false;
            picker.tipEnabled = false;
            picker.focusable = true;
            picker.alpha = 1;
            addChild(picker);
            // Keep the native arrows and keyboard input. The name and the
            // value can also be clicked once to flip a switch.
            var quick:Sprite = new Sprite();
            quick.name = command + "_quick";
            quick.graphics.beginFill(0, 0.001);
            quick.graphics.drawRect(0, -8, 162, 39);
            quick.graphics.drawRect(184, -8, 78, 39);
            quick.graphics.endFill();
            quick.addEventListener(MouseEvent.CLICK, cycle);
            addChild(quick);
            addEventListener(MouseEvent.ROLL_OVER, focus);
            addEventListener(FocusEvent.FOCUS_IN, focus);
            visible = false;
        }

        public function get need():String
        {
            return _need;
        }

        // Unmet: the picker off, its value kept (and saved as it is).
        public function set need(line:String):void
        {
            _need = line;
            picker.enabled = line == null;
            picker.alpha = line == null ? 1 : SrpNeeds.DIMMED;
        }

        public function get ready():Boolean
        {
            return saved != null;
        }

        public function get pending():Boolean
        {
            return ready && String(picker.selectedIndex) != saved;
        }

        public function get restart():Boolean
        {
            return ready && saved != running;
        }

        public function answer(values:Array, choices:Array):void
        {
            if (choices.length < 2 || values.length < 3 || !values[1])
            {
                saved = running = null;
                visible = false;
                return;
            }
            if (!indexIn(values[2], choices) || values.length > 3 && !indexIn(values[3], choices)) return;
            labels = choices;
            saved = values[2];
            // Older startup-only switches reply with just the saved state.
            if (values.length > 3) running = values[3];
            else if (running == null || command == "srp_sun_contact") running = saved;
            picker.label = values[1];
            picker.dataProvider = new DataProvider(labels);
            revert();
        }

        private static function indexIn(value:String, choices:Array):Boolean
        {
            return String(int(value)) == value && int(value) >= 0 && int(value) < choices.length;
        }

        public function revert():void
        {
            if (!ready) return;
            // Keep the initial answer and Cancel out of the user's changes.
            picker.removeEventListener(IndexEvent.INDEX_CHANGE, select);
            picker.selectedIndex = int(saved);
            picker.invalidateSelectedIndex();
            picker.validateNow();
            fit(picker.textField, 160);
            fit(picker.textField2, 88);
            picker.addEventListener(IndexEvent.INDEX_CHANGE, select);
        }

        // A long translation can need a second line. Keep it centred on
        // the arrows, within the row's 40 pixels of pointer space.
        private static function fit(field:TextField, width:Number):void
        {
            var format:TextFormat = field.defaultTextFormat;
            field.width = width;
            field.multiline = true;
            field.wordWrap = true;
            for (var size:int = 15; size >= 12; --size)
            {
                format.size = size;
                field.defaultTextFormat = format;
                field.setTextFormat(format);
                if (field.textHeight <= 35 && field.textWidth + 3 <= width) break;
            }
            field.height = Math.ceil(field.textHeight) + 4;
            field.y = Math.round(12 - field.height / 2);
        }

        private function cycle(event:MouseEvent):void
        {
            if (!ready || !visible || need != null) return;
            picker.selectedIndex = (picker.selectedIndex + 1) % labels.length;
            picker.validateNow();
            fit(picker.textField2, 88);
        }

        private function select(event:IndexEvent):void
        {
            focus(event);
            if (changed != null) changed(event);
        }

        private function focus(event:Event):void
        {
            if (ready && visible) focusRow(this);
        }

        public function save():void
        {
            if (!pending) return;
            saved = String(picker.selectedIndex);
            SrpExe.call(command, saved);
        }
    }
}
