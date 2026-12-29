package scaleform.gfx
{
    import flash.display.DisplayObject;
    import flash.display.Stage;
    import flash.events.EventPhase;
    import flash.events.MouseEvent;
    import flash.geom.Rectangle;

    // LobbyMenu.get_mouse_over decides whether a drag or wheel event
    // belongs to the game camera. Use the same target the player can
    // actually click, including mouseChildren, masks and scrollRect.
    public final class Extensions
    {
        private static var scene:Stage;
        private static var over:DisplayObject;

        private static const kinds:Array = [MouseEvent.MOUSE_OVER, MouseEvent.MOUSE_OUT,
                                            MouseEvent.MOUSE_MOVE, MouseEvent.MOUSE_DOWN];

        // Among the first of the stage's listeners, in its capture and
        // target phases: before the port stops the host's own moves.
        public static function set host(value:Stage):void
        {
            if (scene == value) return;
            var kind:String;
            if (scene != null)
            {
                for each (kind in kinds)
                {
                    scene.removeEventListener(kind, observe, true);
                    scene.removeEventListener(kind, observe, false);
                }
            }
            over = null;
            scene = value;
            if (scene != null)
            {
                for each (kind in kinds)
                {
                    scene.addEventListener(kind, observe, true, int.MAX_VALUE);
                    scene.addEventListener(kind, observe, false, int.MAX_VALUE);
                }
            }
        }

        private static function observe(event:MouseEvent):void
        {
            if (event.eventPhase == EventPhase.BUBBLING_PHASE) return;
            over = event.type == MouseEvent.MOUSE_OUT
                ? event.relatedObject : event.target as DisplayObject;
        }

        // The one caller passes the live pointer position. A removed
        // window or a hidden ancestor must give the camera back.
        public static function getTopMostEntity(x:Number, y:Number, testAll:Boolean = true):DisplayObject
        {
            if (over == null || over.stage != scene) return null;
            for (var item:DisplayObject = over; item != scene; item = item.parent)
            {
                if (!item.visible) return null;
            }
            return over;
        }

        // CLIK's Flash path listens for standard key, focus and mouse
        // events. Its alternative expects additional GFx-only events.
        public static var CLIK_addedToStageCallback:Function;
        public static function set enabled(value:Boolean):void {}
        public static function get enabled():Boolean { return false; }
        public static function get isScaleform():Boolean { return false; }
        public static function get numControllers():uint { return 1; }
        public static function get visibleRect():Rectangle
        {
            return new Rectangle(0,0,scene.stageWidth,scene.stageHeight);
        }
    }
}
