package survarium.rooms
{
    import flash.display.DisplayObject;
    import flash.display.Sprite;
    import flash.events.MouseEvent;
    import flash.text.TextField;
    import survarium.constants.GameMode;

    // The form and ballot share the journal's fittings. Keep the labels
    // separate from the scaled artwork so they keep their original type.
    internal class RoomDetails
    {
        private var look:RoomsSkin;

        public function RoomDetails(look:RoomsSkin)
        {
            this.look = look;
        }

        public function plate(parent:Sprite, art:DisplayObject, x:Number, y:Number, w:Number, h:Number):void
        {
            art.x = x;
            art.y = y;
            art.width = w;
            art.height = h;
            parent.addChild(art);
        }

        public function group(parent:Sprite, x:Number, y:Number):Sprite
        {
            var host:Sprite = new Sprite();
            host.x = x;
            host.y = y;
            parent.addChild(host);
            return host;
        }

        public function label(parent:Sprite, value:String, x:int, y:int, w:int, size:int,
            colour:uint, align:String = "left"):TextField
        {
            var field:TextField = look.text(parent,value,x,y,w,size,colour,align);
            field.y += Math.round(RoomsLook.fitSize(field,12) / 2);
            return field;
        }

        public function tick(host:Sprite, on:Boolean, x:int, y:int):void
        {
            var check:DisplayObject = look.box(on);
            check.x = x;
            check.y = y;
            host.addChild(check);
        }

        // A clipped checkbox still owns an invisible label. A separate
        // hit rectangle gives Scaleform and the fallback mouse route the
        // same bounds, including the space between the check and text.
        public function target(parent:Sprite, w:int, h:int):Sprite
        {
            var hit:Sprite = group(parent,0,0);
            hit.graphics.beginFill(0,0);
            hit.graphics.drawRect(0,0,w,h);
            hit.graphics.endFill();
            return hit;
        }

        public function strip(parent:Sprite, x:int, y:int, w:int, h:int, selected:Boolean):Sprite
        {
            var row:Sprite = group(parent,x,y);
            plate(row,selected ? new SelectedToggleFace() : new ToggleFace(),0,0,w,h);
            return row;
        }

        public function action(host:Sprite, key:String, handler:Function, mask:DisplayObject = null):void
        {
            host.name = key;
            host.buttonMode = true;
            host.mouseChildren = false;
            host.addEventListener(MouseEvent.CLICK,handler);
            look.route(host, function(control:DisplayObject,e:MouseEvent):void
            {
                if (mask == null || mask.hitTestPoint(e.stageX,e.stageY,false))
                    control.dispatchEvent(new MouseEvent(MouseEvent.CLICK,false));
            });
        }

        // Match the loading screen's icon for each type of game. Variants
        // without their own frame retain the original battery emblem.
        public function emblem(parent:Sprite, mode:int, x:int, y:int, size:int):void
        {
            var frame:int = mode == GameMode.TEAM_DEATHMATCH ? 3 : mode == GameMode.RESEARCH ? 2 : 1;
            for each (var entry:Object in ModeIcons.ICONS)
                if (entry.mode == mode) frame = entry.frame;
            var icon:SrvGameModeIcons = new SrvGameModeIcons();
            icon.gotoAndStop(frame);
            icon.scaleX = icon.scaleY = size / 61;
            icon.x = x;
            icon.y = y;
            parent.addChild(icon);
        }
    }
}
