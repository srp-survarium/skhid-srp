package survarium.rooms
{
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.text.TextField;

    // The artwork and coordinates of the original 0.26 room views.
    public class RoomsSkin extends RoomsLook
    {
        internal static const LIST_ROW:int = 42;
        internal static const CELL_Y:int = 10;
        internal static const UPPER_Y:int = 4;
        internal static const LOWER_Y:int = 21;
        internal static const CELL_FONT:int = 17;
        internal static const UPPER_FONT:int = 14;
        internal static const LOWER_FONT:int = 12;
        internal static const STATE_FONT:int = 15;
        internal static const LIST_TOP:int = 52;
        internal static const LIST_SIDE:int = 330;
        internal static const FORM_WIDTH:int = 420;
        internal static const FORM_TOP:int = 50;
        internal static const SIZE_COLUMNS:int = 4;

        public function RoomsSkin(content:Sprite, backdrop:Sprite, font:String, bold:Object)
        {
            super(content, backdrop, font, bold);
        }

        internal function place(win:RoomsWindow, bottom:Number):void
        {
            var k:Number = Math.min(MainScene.stageWidth / RoomsWindow.DESIGN_W, MainScene.stageHeight / RoomsWindow.DESIGN_H);
            win.scaleX = win.scaleY = k;
            _w = int(RoomsWindow.DESIGN_W - RoomsWindow.LEFT - RoomsWindow.RIGHT);
            _h = Math.max(RoomsWindow.MIN_H, int((bottom - RoomsWindow.BOTTOM_GAP) / k - RoomsWindow.TOP));
            win.x = int(RoomsWindow.LEFT * k);
            win.y = int(bottom - RoomsWindow.BOTTOM_GAP - _h * k);
        }

        internal function title(value:String):void
        {
            text(_content, value, 0, 10, _w, 15, 0xD5D8DA, "center");
        }

        internal function frame(view:String):void
        {
            // The shop's look: a near black body with a thin edge, and a slim
            // steel header with the title in the middle and two small square
            // buttons at its right.
            var body:Shape = new Shape();
            var bg:* = body.graphics;
            // The inventory's frame and header, by its colours: a 1 px edge,
            // a near-black band with the bold title in its middle, and a
            // darker line of 3 px under it.
            bg.beginFill(0x3A3E44, 1);
            bg.drawRect(0, 0, _w, _h);
            bg.endFill();
            bg.beginFill(0x131517, 0.97);
            bg.drawRect(1, 1, _w - 2, _h - 2);
            bg.endFill();
            var m:Matrix = new Matrix();
            m.createGradientBox(_w, RoomsLook.HEAD_H, Math.PI / 2, 0, 0);
            bg.beginGradientFill("linear", [0x0F1114, 0x0B0D10], [1, 1], [0, 255], m);
            bg.drawRect(1, 1, _w - 2, RoomsLook.HEAD_H);
            bg.endFill();
            bg.beginFill(0x040507, 1);
            bg.drawRect(1, RoomsLook.HEAD_H + 1, _w - 2, 3);
            bg.endFill();
            _backdrop.addChild(body);
        }

        internal function tab(tab:Sprite, value:String, tabW:Number, on:Boolean):void
        {
            tab.graphics.beginFill(on ? 0x3C2C10 : 0x000000, on ? 0.6 : 0.01);
            tab.graphics.drawRect(0, 0, tabW, RoomsLook.HEAD_H);
            tab.graphics.endFill();
            if (on)
            {
                tab.graphics.beginFill(RoomsLook.GOLD, 1);
                tab.graphics.drawRect(0, RoomsLook.HEAD_H - 3, tabW, 3);
                tab.graphics.endFill();
            }
            text(tab, value, 0, 9, tabW, 15, on ? 0xFFFFFF : RoomsLook.GREY, "center");
        }

        internal function listCount(win:RoomsWindow):void
        {
            text(_content, win.say("st_srp_rooms_servers") + ": " + win._total, 14, LIST_TOP, 200, 16, RoomsLook.LIGHT);
        }

        internal function listHeader(win:RoomsWindow, heads:Array, tableW:Number):void
        {
            // The headers at their rows' x, each as wide as its column: the
            // rows are in the scrolled box (at 14, tableW - 12 wide), the
            // name 10 in.
            for (var h:int = 0; h < heads.length; h++)
                text(_content, win.say(heads[h]).toUpperCase(), 14 + RoomsList.columnX(h, tableW - 12) + (h == 0 ? 10 : 0), LIST_TOP + 32,
                    RoomsList.columnW(h, tableW - 12) - (h == 0 ? 10 : 0), 12, RoomsLook.DIM);
            line(_content, 14, LIST_TOP + 54, tableW - 12);
        }

        internal function waitingMap(x:Number, picH:int):int
        {
            // No map yet: the render's place, empty, at its size.
            var empty:Shape = new Shape();
            empty.graphics.lineStyle(1, 0x26323C);
            empty.graphics.beginFill(0x05080B, 1);
            empty.graphics.drawRect(x, LIST_TOP, LIST_SIDE, picH);
            empty.graphics.endFill();
            _content.addChild(empty);
            return picH;
        }

        internal function tableRow(row:Sprite, width:Number, on:Boolean):void
        {
            row.graphics.beginFill(on ? 0x3C2C10 : 0x000000, on ? 0.6 : 0.01);
            row.graphics.drawRect(0, 0, width, 41);
            row.graphics.endFill();
            if (on)
            {
                row.graphics.beginFill(RoomsLook.GOLD, 1);
                row.graphics.drawRect(0, 0, 3, 41);
                row.graphics.endFill();
            }
            row.graphics.beginFill(0x1E2830, 1);
            row.graphics.drawRect(0, 41, width, 1);
            row.graphics.endFill();
        }

        internal function panel(x:Number, y:Number, w:Number, h:Number):void
        {
            var panel:Shape = new Shape();
            panel.graphics.lineStyle(1, 0x26323C);
            panel.graphics.beginFill(0x080C10, 0.78);
            panel.graphics.drawRect(x, y, w, h);
            panel.graphics.endFill();
            _content.addChild(panel);
        }

        internal function banner(waiting:Boolean):void
        {
            var band:Shape = new Shape();
            band.graphics.beginFill(waiting ? 0x0A0E12 : 0x3C280C, 0.85);
            band.graphics.drawRect(1, 76, _w - 2, 50);
            band.graphics.endFill();
            _content.addChild(band);
        }

        internal function offer(message:String, choice:String, first:String, accept:String,
            onFirst:Function, onAccept:Function, onDismiss:Function):void
        {
            var w:Number = 560;
            var h:Number = choice ? 178 : 150;
            var x:Number = int((_w - w) / 2);
            var y:Number = int((_h - h) / 2);
            var box:Shape = new Shape();
            box.graphics.beginFill(0x3A3E44, 1);
            box.graphics.drawRect(x, y, w, h);
            box.graphics.endFill();
            box.graphics.beginFill(0x131517, 1);
            box.graphics.drawRect(x + 1, y + 1, w - 2, h - 2);
            box.graphics.endFill();
            _content.addChild(box);
            var tf:TextField = text(_content, "", x + 20, y + 18, w - 40, 15, RoomsLook.LIGHT, "center");
            tf.multiline = true;
            tf.wordWrap = true;
            tf.height = 48;
            tf.text = message;
            if (choice)
                RoomsLook.fitSize(text(_content, choice, x + 20, y + 80, w - 40, 16, RoomsLook.GOLD, "center"), 12);
            var bw:Number = choice ? 250 : 200;
            var by:Number = y + h - 50;
            button(_content, first, x + w / 2 - bw - 8, by, bw, onFirst, null, 32);
            button(_content, accept, x + w / 2 + 8, by, bw, onAccept, null, 32, true);
        }
    }
}
