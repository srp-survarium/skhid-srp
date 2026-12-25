package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.geom.Rectangle;
   import flash.utils.getDefinitionByName;
   import scaleform.clik.controls.ScrollBar;

   // A mission's task list too long for its column: whole rows only, turned by the wheel and by the lobby's own
   // slim scroll bar, which stands right of the column.
   public class MissionScroll extends Sprite
   {
      private static const BAR_APART:Number = 4;

      // The rows as {box, top, bottom}, from the top, each box drawn where its row would stand unscrolled.
      private var _spans:Array;
      private var _shown:Rectangle;
      private var _bar:ScrollBar;

      // `list` holds the boxes of `spans`; `shown`: the column's room for them. `sought`: a row that is to be
      // in sight at the opening, -1 none.
      public function MissionScroll(list:Sprite, spans:Array, sought:int, shown:Rectangle)
      {
         _spans = spans;
         _shown = shown;
         // nearly clear, not clear: the game gives no wheel or press to a fill of alpha 0
         graphics.beginFill(0,0.01);
         graphics.drawRect(shown.x,shown.y,shown.width,shown.height);
         graphics.endFill();
         addChild(list);
         var Bar:Class = getDefinitionByName("SrvScrollBarSkinned") as Class;
         _bar = new Bar() as ScrollBar;
         _bar.x = shown.right + BAR_APART;
         _bar.y = shown.y;
         addChild(_bar);
         _bar.setActualSize(_bar.width,shown.height);
         // the last row at the top of the last page: from there on every row is in sight
         var last:int = this.firstShowing(spans.length - 1);
         _bar.setScrollProperties(spans.length - last,0,last,1);
         _bar.trackScrollPageSize = spans.length - last;
         _bar.position = sought < 0 ? 0 : this.firstShowing(sought);
         _bar.addEventListener(Event.SCROLL,this.turn);
         _bar.validateNow();
         this.turn();
         addEventListener(MouseEvent.MOUSE_WHEEL,this.onWheel);
         addEventListener(MouseEvent.MOUSE_DOWN,this.onPress);
      }

      // The first row to show so that the row `sought` is in sight: the top one where it is so from there.
      private function firstShowing(sought:int) : int
      {
         var first:int = 0;
         while(first < sought && _spans[sought].bottom - _spans[first].top > _shown.height)
         {
            first++;
         }
         return first;
      }

      // The rows from the bar's place on, as many as fit whole.
      private function turn(event:Event = null) : void
      {
         var first:int = Math.round(_bar.position);
         var up:Number = _spans[first].top - _shown.y;
         for(var i:int = 0; i < _spans.length; i++)
         {
            _spans[i].box.y = -up;
            _spans[i].box.visible = i >= first && _spans[i].bottom - up <= _shown.bottom;
         }
      }

      private function onWheel(e:MouseEvent) : void
      {
         // the bar turns itself
         if(!_bar.contains(e.target as DisplayObject))
         {
            _bar.position += e.delta > 0 ? -1 : 1;
         }
      }

      // The game can give a press on the bar to what holds it (docs/notes/rooms.md, "Presses"): it is handed
      // on to the bar's own part under the pointer.
      private function onPress(e:MouseEvent) : void
      {
         var target:DisplayObject = e.target as DisplayObject;
         if(_bar.contains(target) || !_bar.hitTestPoint(e.stageX,e.stageY))
         {
            return;
         }
         var part:Sprite = _bar.thumb.hitTestPoint(e.stageX,e.stageY) ? _bar.thumb : _bar.track;
         part.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN));
      }
   }
}
