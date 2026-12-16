package survarium.rooms
{
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import scaleform.clik.controls.Button;
    import scaleform.clik.events.ButtonEvent;
    import survarium.data.LocalizationData;
    import survarium.messages.WorkshopPaper;

    // The full-size wide plate, tab and button timelines are the lobby's.
    // The lists, map pool, vote and form share the existing room controller.
    public class RoomsSkin extends RoomsLook
    {
        internal static const LIST_ROW:int = 86;
        private var floor:Number;

        public function RoomsSkin(content:Sprite, backdrop:Sprite, font:String, bold:Object)
        {
            super(content, backdrop, font, true);
        }

        internal function place(win:RoomsWindow, bottom:Number):void
        {
            floor = bottom > 152 ? bottom : MainScene.stageHeight - 32;
            position(win,win._view);
        }

        // The standalone directory uses the compact ranking window. Once
        // joined, both tabs share the journal and its fixed header.
        private function position(win:RoomsWindow, view:String):void
        {
            if (view == "list") win.listView.selectAvailable();
            var directory:Boolean = view == "list" && !win.inRoom;
            _w = directory ? 817 : 1250;
            _h = directory ? win.listView.height : 710;
            var bounds:int = directory ? win.listView.reserve : _h;
            var room:Number = floor - 152;
            var scale:Number = Math.min(1, (MainScene.stageWidth - 224) / _w, room / bounds);
            win.scaleX = win.scaleY = scale;
            win.x = Math.round((MainScene.stageWidth - _w * scale) / 2);
            win.y = 140 + Math.round((room - bounds * scale) / 2);
        }

        internal function frame(view:String):void
        {
            // Changing views does not generate a stage layout event.
            position(_backdrop.parent as RoomsWindow,view);
            if (_w == 817)
            {
                // Preserve the leaderboard's native corners, column header
                // and footer. Omit the player profile and its statistic slots.
                slice(0,0,52);
                slice(52,160,58);
                // Keep one continuous sheet behind long rosters. Repeating
                // the top of the grain left a seam across the member rows.
                var body:int = _h - 195;
                var source:int = Math.min(454,body);
                slice(110,221,source).scaleY = body / source;
                slice(_h - 85,676,85);
            }
            else _backdrop.addChild(new RoomsPanelArt());
        }

        private function slice(y:int, source:int, height:int):RoomDirectoryPlate
        {
            var plate:RoomDirectoryPlate = new RoomDirectoryPlate();
            plate.scrollRect = new Rectangle(0,source,817,height);
            plate.y = y;
            _backdrop.addChild(plate);
            return plate;
        }

        internal function title(value:String):void
        {
            var title:PanelTitle = new PanelTitle();
            title.name = "roomTitle";
            title.label.text = value;
            title.x = int((_w - 360) / 2);
            title.y = 9;
            _content.addChild(title);
        }

        internal function tab(host:Sprite, value:String, width:Number, on:Boolean):void
        {
            var button:SrvInventoryTabButton = new SrvInventoryTabButton();
            button.scaleX = (width - 1) / 185;
            button.scaleY = 42 / 46;
            button.y = 3;
            button.data = {name:value.toUpperCase(),index:2};
            button.selected = on;
            button.focusable = false;
            host.addChild(button);
        }

        override internal function closeButton(handler:Function):void
        {
            var button:ButtonCloseWindow2 = new ButtonCloseWindow2();
            button.name = "roomClose";
            button.x = _w - 46;
            button.y = 7;
            button.focusable = false;
            button.addEventListener(ButtonEvent.CLICK, handler);
            _content.addChild(button);
            routeButton(button);
        }

        override internal function button(box:Sprite, label:String, x:Number, y:Number, w:Number, handler:Function,
            data:Object = null, h:Number = 32, primary:Boolean = false):*
        {
            var button:Button = primary ? new SvButton1() : new SvButton2();
            button.focusable = false;
            button.label = label;
            button.data = data;
            button.x = x;
            button.y = y;
            box.addChild(button);
            button.setSize(w, h);
            button.validateNow();
            button.addEventListener(ButtonEvent.CLICK, handler);
            routeButton(button);
            return button;
        }

        override internal function footerStrip(y:Number):void
        {
            line(_content, 9, y - 2, _w - 18);
        }

        override internal function box(on:Boolean):DisplayObject
        {
            // Only the check itself is visible. The view owns the localized
            // label and the whole line's hit area.
            var tick:CheckBoxShared = new CheckBoxShared();
            tick.focusable = false;
            tick.selected = on;
            tick.validateNow();
            tick.scrollRect = new Rectangle(0,0,24,24);
            tick.scaleX = tick.scaleY = .8;
            tick.y = 13;
            return tick;
        }

        override public function text(host:Sprite, value:String, x:Number, y:Number, w:Number, size:Number,
            color:uint, align:String = "left"):TextField
        {
            if (color == RoomsLook.LIGHT) color = 0xd9e2e1;
            else if (color == RoomsLook.GOLD) color = 0xf2c98f;
            else if (color == RoomsLook.GREY) color = 0xb7bfbb;
            else if (color == RoomsLook.DIM) color = 0x9f9e94;
            return super.text(host,value,x,y,w,size,color,align);
        }

        override internal function input(host:Sprite, x:Number, y:Number, value:String):TextField
        {
            var field:TextField = super.input(host,x,y,value);
            field.borderColor = 0x65594f;
            field.backgroundColor = 0x120f0c;
            return field;
        }

        override internal function line(host:Sprite, x:Number, y:Number, width:Number):void
        {
            var rule:Shape = new Shape();
            rule.graphics.beginFill(0x75695c, .45);
            rule.graphics.drawRect(x, y, width, 1);
            rule.graphics.endFill();
            host.addChild(rule);
        }

        override internal function footer(buttons:Array, at:Number = -1):Array
        {
            var controls:Array = [];
            for(var i:int = 0; i < buttons.length; ++i)
            {
                var action:Array = buttons[i];
                var x:int = i == 0 ? (_w == 817 ? 34 : 74) : _w - 207;
                controls.push(button(_content,action[0],x,_h - 58,174,action[1],action[2],34,i > 0));
            }
            return controls;
        }

        internal function offer(message:String, choice:String, first:String, accept:String,
            onFirst:Function, onAccept:Function, onDismiss:Function):void
        {
            var host:Sprite = new Sprite();
            host.name = "roomOffer";
            _content.addChild(host);
            var body:TextField = text(host,first,16,54,372,17,RoomsLook.LIGHT,"center");
            var bw:int = Math.max(176,Math.ceil(body.textWidth) + 32);
            body.text = accept;
            bw = Math.min(290,Math.max(bw,Math.ceil(body.textWidth) + 32));
            var w:int = 2 * bw + 40;
            body.width = w - 32;
            body.wordWrap = body.multiline = true;
            body.text = message;
            body.height = Math.ceil(body.textHeight) + 6;
            var by:int = body.y + body.height + 16;
            if (choice)
            {
                RoomsLook.fitSize(text(host,choice,16,by - 10,w - 32,16,RoomsLook.GOLD,"center"),12);
                by += 26;
            }
            var h:int = by + 48;
            host.x = int((_w - w) / 2);
            host.y = int((_h - h) / 2);
            host.addChildAt(new WorkshopPaper(w,h),0);
            var title:TextField = text(host,"",13,8,w - 62,21,RoomsLook.LIGHT);
            WorkshopPaper.heading(title,w - 62);
            title.text = LocalizationData.getName("st_srp_loadout_title");
            var close:ButtonCloseWindow2 = new ButtonCloseWindow2();
            close.x = w - 46;
            close.y = 3;
            close.name = "offerClose";
            close.focusable = false;
            host.addChild(close);
            close.addEventListener(ButtonEvent.CLICK,onDismiss);
            routeButton(close);
            button(host,first,16,by,bw,onFirst,null,34);
            button(host,accept,w - 16 - bw,by,bw,onAccept,null,34,true);
        }
    }
}
