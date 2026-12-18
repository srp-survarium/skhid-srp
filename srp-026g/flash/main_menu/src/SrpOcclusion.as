package
{
    import flash.display.MovieClip;
    import scaleform.clik.data.DataProvider;
    import scaleform.clik.events.IndexEvent;

    // The Distance detail picker with patch 83's user.cfg storage. The exe
    // sends the translated choices in index order and applies a save at once.
    public class SrpOcclusion
    {
        public static const NAME:String = "srp_occlusion";
        private static const ACCURATE:int = 0;
        private static const FAST:int = 1;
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
            picker.dataProvider = new DataProvider(values.slice(4));
            saved = values[2];
            revert();
        }

        public function get ready():Boolean
        {
            return saved != null;
        }

        public function get pending():Boolean
        {
            return ready && picker.selectedIndex != int(saved);
        }

        public function save():void
        {
            if (!pending) return;
            saved = String(picker.selectedIndex);
            SrpExe.call(NAME, saved);
        }

        public function revert():void
        {
            if (!ready) return;
            // CLIK dispatches a queued index change on draw. Finish the
            // baseline here so opening or cancelling cannot select Custom.
            picker.removeEventListener(IndexEvent.INDEX_CHANGE, onPick);
            picker.selectedIndex = int(saved);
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
