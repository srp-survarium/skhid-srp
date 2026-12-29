package
{
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import scaleform.clik.data.DataProvider;
    import scaleform.clik.events.ListEvent;

    // A graphics list whose saved choice and running choice can differ until restart.
    public class SrpGraphicsList
    {
        private var command:String;

        public var menu:DropdownMenuSkinnedLabel;
        // The saved and running choices' indexes; "" until the exe answers.
        private var saved:String = "";
        private var running:String = "";

        public function SrpGraphicsList(content:MovieClip, command:String, instanceName:String)
        {
            menu = new DropdownMenuSkinnedLabel();
            this.command = command;
            menu.name = instanceName;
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

        // The current output no longer supports this setting. Forget
        // any pending change as well as the old restart indication.
        public function unavailable():void
        {
            saved = running = "";
            menu.visible = false;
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
                SrpExe.call(command, saved);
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
