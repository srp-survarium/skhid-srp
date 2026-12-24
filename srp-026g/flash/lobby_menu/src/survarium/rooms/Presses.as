package survarium.rooms
{
    import flash.display.DisplayObject;
    import flash.display.DisplayObjectContainer;
    import flash.display.Sprite;
    import flash.events.MouseEvent;
    import flash.geom.Point;
    import flash.geom.Rectangle;
    import scaleform.clik.controls.Button;
    import scaleform.clik.events.ButtonEvent;
    import scaleform.gfx.MouseEventEx;

    // The presses of a window's controls (the left button): the one place that makes a control
    // pressable. The game gives some presses to the window's content instead of the control under
    // the pointer (rooms.md, "Presses"), so they are all heard at the content, as the button goes
    // down: the control given the press acts, else the last one added that is drawn at that point.
    public class Presses
    {
        private var _content:Sprite;
        // Each as {control, act}, in the order drawn.
        private var _controls:Array = [];
        // A scrolled box's rows, and where in the content the box shows them.
        private var _rows:Sprite;
        private var _rowsShown:Rectangle;
        // The press under way has acted.
        private var _acted:Boolean = false;

        public function Presses(content:Sprite)
        {
            super();
            _content = content;
            content.addEventListener(MouseEvent.MOUSE_DOWN, onDown);
            content.addEventListener(MouseEvent.CLICK, onClickFirst, true);
        }

        // `act(control)` at each press of `control`.
        public function add(control:DisplayObject, act:Function):void
        {
            var drawn:Sprite = control as Sprite;
            if (drawn != null)
            {
                drawn.buttonMode = true;
                drawn.mouseChildren = false;
            }
            _controls.push({"control": control, "act": act});
        }

        // One of the game's own buttons, which clicks by itself when the press is given to it.
        public function addButton(button:Button):void
        {
            _controls.push({"control": button, "act": click});
        }

        // The rows of a scrolled box take a press only inside `shown` (in the content).
        public function showRowsIn(rows:Sprite, shown:Rectangle):void
        {
            _rows = rows;
            _rowsShown = shown;
        }

        // The window is drawn anew, or something is put over it.
        public function clear():void
        {
            _controls = [];
            _rows = null;
        }

        // The control a press is for; null for none.
        public function controlOf(e:MouseEvent):DisplayObject
        {
            var pressed:Object = pressedBy(e);
            return pressed != null ? pressed.control : null;
        }

        // Whether `control` is drawn under the pointer: a scrolled box's row not where it lies
        // hidden, under the window's head or foot.
        public function isAt(control:DisplayObject, e:MouseEvent):Boolean
        {
            if (control.stage == null || !control.visible || !control.hitTestPoint(e.stageX, e.stageY, false))
                return false;
            return _rows == null || !holds(_rows, control)
                || _rowsShown.containsPoint(_content.globalToLocal(new Point(e.stageX, e.stageY)));
        }

        private function onDown(e:MouseEvent):void
        {
            _acted = false;
            if (!isLeft(e))
                return;
            var pressed:Object = pressedBy(e);
            if (pressed == null || pressed.control is Button && holds(pressed.control, e.target as DisplayObject))
                return;
            _acted = true;
            pressed.act(pressed.control);
        }

        // The press may have drawn another control under the pointer: the click that ends it is not
        // for that one.
        private function onClickFirst(e:MouseEvent):void
        {
            if (_acted && isLeft(e))
                e.stopImmediatePropagation();
        }

        // Of `_controls` the one the game gave the press, else the last one drawn under the pointer.
        // The first is not asked for its place (`isAt`): what a mask hides is given no press.
        private function pressedBy(e:MouseEvent):Object
        {
            var under:Object = null;
            for each (var each:Object in _controls)
            {
                if (holds(each.control, e.target as DisplayObject))
                    return each;
                if (isAt(each.control, e))
                    under = each;
            }
            return under;
        }

        // Whether `inside` is `control` or a part of it.
        private static function holds(control:DisplayObject, inside:DisplayObject):Boolean
        {
            var parts:DisplayObjectContainer = control as DisplayObjectContainer;
            return control == inside || parts != null && parts.contains(inside);
        }

        // The click of a button of the game's, as it does it itself, sound and all.
        private static function click(button:Button):void
        {
            if (!button.enabled)
                return;
            RoomsLook.clickSound();
            button.dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
        }

        private static function isLeft(e:MouseEvent):Boolean
        {
            var ex:MouseEventEx = e as MouseEventEx;
            return ex == null || ex.buttonIdx == MouseEventEx.LEFT_BUTTON;
        }
    }
}
