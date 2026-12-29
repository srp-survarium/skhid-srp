package scaleform.gfx
{
    import flash.display.DisplayObject;
    import flash.display.DisplayObjectContainer;
    import flash.display.InteractiveObject;
    import flash.display.Sprite;
    import flash.display.Stage;
    import flash.events.FocusEvent;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import flash.text.TextFieldType;

    // The exported movies carry empty declarations for GFx's native class.
    // The game has one mouse and one keyboard. Keep just one focus owner,
    // the Flash stage, including when a modal window takes or returns focus.
    public final class FocusManager
    {
        private static var owner:Stage;
        public static function get host():Stage { return owner; }
        public static function set host(value:Stage):void
        {
            if (value == owner) return;
            if (owner)
            {
                owner.removeEventListener(FocusEvent.KEY_FOCUS_CHANGE,nativeFocus,true);
                owner.removeEventListener(FocusEvent.KEY_FOCUS_CHANGE,nativeFocus);
            }
            owner = value;
            if (owner)
            {
                owner.addEventListener(FocusEvent.KEY_FOCUS_CHANGE,nativeFocus,true,100);
                owner.addEventListener(FocusEvent.KEY_FOCUS_CHANGE,nativeFocus,false,100);
            }
        }

        // CLIK handles the key in InputDelegate before the player
        // proposes a second focus change. The latter must not update
        // either the stage or CLIK's own currentFocusLookup.
        private static function nativeFocus(event:FocusEvent):void
        {
            if (!disableFocusKeys) return;
            event.preventDefault();
            event.stopImmediatePropagation();
        }
        public static var disableFocusKeys:Boolean;
        public static var alwaysEnableArrowKeys:Boolean;
        private static var modal:Sprite;

        public static function get numFocusGroups():uint { return 1; }
        public static function getControllerFocusGroup(index:uint):uint { return 0; }
        public static function getControllerMaskByFocusGroup(group:uint):uint { return group == 0 ? 1 : 0; }
        public static function setControllerFocusGroup(index:uint, group:uint):Boolean
        {
            return index == 0 && group == 0;
        }
        public static function getFocusGroupMask(target:InteractiveObject):uint { return 1; }
        public static function setFocusGroupMask(target:InteractiveObject, mask:uint):void {}

        public static function getFocus(index:uint = 0):InteractiveObject
        {
            return host ? host.focus : null;
        }

        public static function setFocus(target:InteractiveObject, index:uint = 0):void
        {
            if (target && target.stage) host = target.stage;
            if (host && (!target || target.stage)) host.focus = target;
        }

        public static function getModalClip(index:uint = 0):Sprite
        {
            return modal && modal.stage ? modal : null;
        }

        public static function setModalClip(target:Sprite, index:uint = 0):void
        {
            modal = target;
            if (target && target.stage) host = target.stage;
        }

        private static function collect(root:DisplayObjectContainer, choices:Array):void
        {
            if (!root.tabChildren) return;
            for (var i:int = 0; i < root.numChildren; ++i)
            {
                var child:InteractiveObject = root.getChildAt(i) as InteractiveObject;
                if (!child || !child.visible) continue;
                if (child is TextField && TextField(child).type != TextFieldType.INPUT) continue;
                if (child.tabEnabled)
                {
                    var r:Rectangle = child.getBounds(host);
                    choices.push({ target:child, x:r.x, y:r.y, order:child.tabIndex });
                }
                else if (child is DisplayObjectContainer)
                {
                    collect(DisplayObjectContainer(child), choices);
                }
            }
        }

        public static function findFocus(direction:String, parent:DisplayObjectContainer = null,
            loop:Boolean = false, start:InteractiveObject = null, includeAll:Boolean = false,
            index:uint = 0):InteractiveObject
        {
            // CLIK also asks about Backspace ("back"), Enter, Home,
            // Escape and other commands. None is a spatial direction.
            if (direction != "tab" && direction != "shifttab" &&
                direction != "up" && direction != "down" &&
                direction != "left" && direction != "right") return null;
            if (start && start.stage) host = start.stage;
            if (!parent) parent = getModalClip() || host;
            if (!parent) return null;
            var choices:Array = [];
            collect(parent, choices);
            if (!choices.length) return null;
            choices.sortOn(["order","y","x"], [Array.NUMERIC, Array.NUMERIC, Array.NUMERIC]);
            var current:int = -1;
            var i:int;
            for (i = 0; i < choices.length; ++i)
            {
                var target:InteractiveObject = choices[i].target;
                // A CLIK TextInput exposes the tab stop of its child
                // TextField. The stage can hold either while it draws.
                if (target == start || (start && target is DisplayObjectContainer &&
                    DisplayObjectContainer(target).contains(start))) current = i;
            }
            if (direction == "tab" || direction == "shifttab" || current < 0)
            {
                var next:int = direction == "shifttab" ? current - 1 : current + 1;
                if (next < 0) next = choices.length - 1;
                return choices[next % choices.length].target;
            }

            var horizontal:Boolean = direction == "left" || direction == "right";
            var sign:int = direction == "left" || direction == "up" ? -1 : 1;
            var best:Number = Infinity;
            var candidate:InteractiveObject = null;
            for (i = 0; i < choices.length; ++i)
            {
                if (i == current) continue;
                var dx:Number = choices[i].x - choices[current].x;
                var dy:Number = choices[i].y - choices[current].y;
                var along:Number = sign * (horizontal ? dx : dy);
                if (along <= 0)
                {
                    if (!loop) continue;
                    along += horizontal ? host.stageWidth : host.stageHeight;
                }
                var distance:Number = along + 2 * Math.abs(horizontal ? dy : dx);
                if (distance < best)
                {
                    best = distance;
                    candidate = choices[i].target;
                }
            }
            return candidate;
        }

        public static function moveFocus(direction:String, start:InteractiveObject = null,
            includeAll:Boolean = false, index:uint = 0):InteractiveObject
        {
            var target:InteractiveObject = findFocus(direction, null, true, start || getFocus(), includeAll, index);
            if (target) setFocus(target);
            return target;
        }
    }
}
