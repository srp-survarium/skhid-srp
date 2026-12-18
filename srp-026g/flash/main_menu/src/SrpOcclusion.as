package
{
    import flash.display.MovieClip;
    import scaleform.clik.data.DataProvider;
    import scaleform.clik.events.IndexEvent;

    // Quality increases to the right, like Distance detail. Patch 83 sends
    // Accurate ("0", the default) before Fast ("1"). Only the picker reverses them.
    public class SrpOcclusion
    {
        public static const NAME:String = "srp_occlusion";
        private static const FAST:int = 0;
        private static const ACCURATE:int = 1;
        // Native Graphics quality indices, as in the other quality pickers.
        private static const HIGH:int = 3;
        private static const ULTRA:int = 4;
        private static const CUSTOM:int = 5;

        public var picker:OptionStepperCyclic;
        public var changed:Function;
        private var content:MovieClip;
        private var saved:String;

        public function SrpOcclusion(content:MovieClip)
        {
            this.content = content;
            picker = new OptionStepperCyclic();
            picker.name = "_" + NAME;
            picker.enableInitCallback = false;
            picker.alpha = 1;
            picker.visible = false;
            content.addChild(picker);
        }

        public function answer(values:Array):void
        {
            if (values.length != 6 || (values[2] != "0" && values[2] != "1")) return;
            picker.label = values[1];
            picker.dataProvider = new DataProvider([values[5], values[4]]);
            saved = values[2];
            revert();
        }

        public function get ready():Boolean
        {
            return saved != null;
        }

        private function state():String
        {
            return picker.selectedIndex == ACCURATE ? "0" : "1";
        }

        public function get pending():Boolean
        {
            return ready && state() != saved;
        }

        public function save():void
        {
            if (!pending) return;
            saved = state();
            SrpExe.call(NAME, saved);
        }

        public function revert():void
        {
            if (!ready) return;
            // CLIK dispatches a queued index change on draw. Finish the
            // baseline here so opening or cancelling cannot select Custom.
            picker.removeEventListener(IndexEvent.INDEX_CHANGE, onPick);
            picker.selectedIndex = saved == "0" ? ACCURATE : FAST;
            picker.invalidateSelectedIndex();
            picker.validateNow();
            picker.addEventListener(IndexEvent.INDEX_CHANGE, onPick);
        }

        private static function requiresAccurate(preset:int):Boolean
        {
            return preset == HIGH || preset == ULTRA;
        }

        public function applyPreset(preset:int):void
        {
            if (!ready || !requiresAccurate(preset)) return;
            picker.selectedIndex = ACCURATE;
            picker.validateNow();
        }

        private function onPick(event:IndexEvent):void
        {
            var preset:OptionStepperCyclic = content["_overall_graphics"] as OptionStepperCyclic;
            if (picker.selectedIndex == FAST && preset && requiresAccurate(preset.selectedIndex))
            {
                preset.selectedIndex = CUSTOM;
                preset.validateNow();
            }
            changed(event);
        }
    }
}
