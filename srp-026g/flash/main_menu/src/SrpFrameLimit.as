package
{
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import scaleform.clik.data.DataProvider;
    import scaleform.clik.events.ListEvent;

    // The Graphics tab's "Frame rate limit" list (docs/notes/dxvk-option.md): Off, 60, 120, 144, 165, 240, a
    // row of the left column under Vertical sync, built as the tab's Monitor list. Exe patch 83 keeps it in
    // user.cfg (`srp_dxvk_frame_limit`); with DirectX 11 patch 255 holds the frames to it at once, with
    // Vulkan/DXVK DXVK's own limiter takes it at the next start. Part of the Renderer's change of the tab
    // (SrpRendererChoice: Apply saves it, Cancel puts the saved one back). The exe answers
    // ExternalInterface.call(NAME[, index]) with root.srp_check_option(NAME, label, saved, running, the
    // choices' texts), running the limit this process runs (DXVK's of the start; without DXVK the saved one).
    public class SrpFrameLimit
    {
        public static const NAME:String = "srp_dxvk_frame_limit";
        // The game's tooltip (SrvProfileTipRenderer), as the Vulkan options' hints.
        private static const TIP:String = "SrvProfileTipRenderer";

        public var menu:DropdownMenuSkinnedLabel;
        // The saved and running choices' indexes; "" until the exe answers.
        private var saved:String = "";
        private var running:String = "";

        public function SrpFrameLimit(content:MovieClip)
        {
            menu = new DropdownMenuSkinnedLabel();
            menu.name = "_srp_frame_limit";
            SrpRendererChoice.style(menu);
            // Scaleform leaves a script-created control fully transparent.
            menu.alpha = 1;
            menu.visible = false;
            content.addChild(menu);
        }

        public function listen(handler:Function):void
        {
            menu.addEventListener(ListEvent.INDEX_CHANGE, handler);
        }

        public function hint(text:String):void
        {
            menu.tooltipRendererName = TIP;
            menu.tipData = {name: text};
        }

        // The exe's answer: the name, the label, the saved and running indexes, the choices.
        public function answer(values:Array):void
        {
            if (values.length < 5)
            {
                return;
            }
            menu.dataProvider = new DataProvider(values.slice(4));
            menu.menuRowCount = values.length - 4;
            menu.label = values[1];
            saved = values[2];
            running = values[3];
            menu.selectedIndex = int(saved);
        }

        public function get ready():Boolean
        {
            return saved != "";
        }

        public function get pending():Boolean
        {
            return saved != "" && String(menu.selectedIndex) != saved;
        }

        // The saved limit is not the one this process runs (DXVK's, until the next start).
        public function get restart():Boolean
        {
            return saved != running;
        }

        public function save():void
        {
            if (pending)
            {
                saved = String(menu.selectedIndex);
                SrpExe.call(NAME, saved);
            }
        }

        public function revert():void
        {
            if (saved != "")
            {
                menu.selectedIndex = int(saved);
            }
        }

        // At `row`'s place and size (the Renderer list's), at `y`.
        public function layout(row:DisplayObject, y:Number):void
        {
            menu.x = row.x;
            menu.y = y;
            menu.width = row.width;
        }
    }
}
