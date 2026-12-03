package
{
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import flash.events.Event;

    // The Graphics tab's "Borderless" checkbox on Fullscreen's row (docs/notes/borderless.md): the game's fullscreen
    // a window without a frame over its monitor instead of the exclusive one. Exe patch 83 keeps it in user.cfg
    // (`srp_borderless`); the next start reads it (exe patch 275). Usable while the tab's Fullscreen checkbox is
    // ticked, as it shows before Apply. Part of the Renderer's change of the tab (SrpRendererChoice: Apply saves
    // it, Cancel puts the saved one back, its "Applies after restart." note). The exe answers
    // ExternalInterface.call(NAME[, "1" or "0"]) with root.srp_check_option(NAME, label, saved, running), running
    // "1" when this process's fullscreen is borderless.
    public class SrpBorderless
    {
        public static const NAME:String = "srp_borderless";
        // Right of Fullscreen's label, at least.
        private static const GAP:Number = 16;

        public var box:CheckBoxSkinned;
        // The saved and running states, "1" or "0"; "" until the exe answers.
        private var saved:String = "";
        private var running:String = "";
        // The tab's Fullscreen checkbox (the timeline makes a new one at each visit of the tab).
        private var fullscreen:Object;

        public function SrpBorderless(content:MovieClip)
        {
            box = new CheckBoxSkinned();
            box.name = "_" + NAME;
            box.autoSize = "none";
            box.enableInitCallback = false;
            box.focusable = true;
            box.selected = false;
            // Scaleform leaves a script-created control fully transparent.
            box.alpha = 1;
            box.visible = false;
            content.addChild(box);
        }

        public function listen(handler:Function):void
        {
            box.addEventListener(Event.SELECT, handler);
        }

        // The exe's answer: the name, the label, the saved and running states.
        public function answer(values:Array):void
        {
            if (values.length < 4 || (values[2] != "1" && values[2] != "0") || (values[3] != "1" && values[3] != "0"))
            {
                return;
            }
            box.label = values[1];
            saved = values[2];
            running = values[3];
            box.selected = saved == "1";
        }

        public function get ready():Boolean
        {
            return saved != "";
        }

        public function get pending():Boolean
        {
            return saved != "" && state() != saved;
        }

        // The saved state is not this process's (until the next start).
        public function get restart():Boolean
        {
            return saved != running;
        }

        public function save():void
        {
            if (pending)
            {
                saved = state();
                SrpExe.call(NAME, saved);
            }
        }

        public function revert():void
        {
            if (saved != "")
            {
                box.selected = saved == "1";
            }
        }

        // On Fullscreen's row: at `column` (the lists' boxes' left edge), or right of Fullscreen's label when that
        // reaches further; usable while Fullscreen is ticked.
        public function layout(fullscreenBox:DisplayObject, column:Number):void
        {
            if (fullscreen != fullscreenBox)
            {
                if (fullscreen != null)
                {
                    fullscreen.removeEventListener(Event.SELECT, onFullscreen);
                }
                fullscreen = fullscreenBox;
                if (fullscreen != null)
                {
                    fullscreen.addEventListener(Event.SELECT, onFullscreen);
                }
            }
            if (fullscreen == null)
            {
                return;
            }
            var label:Number = fullscreen.x;
            if (fullscreen.textField != null)
            {
                label += (fullscreen.textField.x + fullscreen.textField.textWidth) * fullscreen.scaleX;
            }
            box.x = Math.max(column, label + GAP);
            box.y = fullscreen.y;
            onFullscreen(null);
        }

        private function onFullscreen(event:Event):void
        {
            box.enabled = fullscreen != null && fullscreen.selected;
        }

        private function state():String
        {
            return box.selected ? "1" : "0";
        }
    }
}
