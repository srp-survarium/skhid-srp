package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.events.Event;
   import flash.geom.Rectangle;
   import flash.utils.getTimer;

   // Keeps the words of a mission's markers apart: each frame it measures the pins' words and the names, has them
   // placed (MarkerLayout) and moves them. The pins' pictures and the arrows over men keep their places, and so do the
   // hud's words (mission_keep_clear). While no pin shows and no name is the mission's, nothing is moved.
   public class MissionArrangement
   {
      private var _layer:DisplayObjectContainer;
      // The pins' layer and its markers, and the players' and objects' markers by id.
      private var _pins:DisplayObject;
      private var _pinMarkers:Array;
      private var _markers:Object;
      private var _layout:MarkerLayout = new MarkerLayout();
      private var _keep:Array = [];
      private var _screen:Rectangle = null;
      private var _on:Boolean = false;

      public function MissionArrangement(layer:DisplayObjectContainer, pins:DisplayObject, pinMarkers:Array, markers:Object)
      {
         _layer = layer;
         _pins = pins;
         _pinMarkers = pinMarkers;
         _markers = markers;
      }

      // The screen's width and height, then x, y, width and height of each box of the hud's words.
      public function keepClear(values:Array) : void
      {
         _screen = new Rectangle(0,0,values[0],values[1]);
         _keep = [];
         for(var i:int = 2; i + 3 < values.length; i += 4)
         {
            // the exe tells a fixed count of values, zeros where there is no box
            if(values[i + 2] > 0)
            {
               _keep.push(new Rectangle(values[i],values[i + 1],values[i + 2],values[i + 3]));
            }
         }
      }

      // Something of a mission's is told: from now on the frames are looked at.
      public function start() : void
      {
         if(!_on)
         {
            _on = true;
            _layer.addEventListener(Event.ENTER_FRAME,this.arrange);
         }
      }

      // Another match's icons begin.
      public function stop() : void
      {
         _layer.removeEventListener(Event.ENTER_FRAME,this.arrange);
         _on = false;
         _keep = [];
         _layout.clear();
      }

      private function arrange(event:Event = null) : void
      {
         var items:Array = [];
         var blocks:Array = _keep.concat();
         var ofTheMission:Boolean = false;
         for(var slot:int = 0; slot < _pinMarkers.length; slot++)
         {
            var pin:MissionMarker = _pinMarkers[slot];
            if(pin.visible && _pins.visible)
            {
               ofTheMission = true;
               blocks.push(pin.picture);
               items.push({key:"pin" + slot,rank:slot == 0 ? 0 : 1,home:pin.words,pin:pin});
            }
         }
         var names:Array = [];
         for(var id:String in _markers)
         {
            var marker:HUDMarker = _markers[id];
            if(!marker.visible)
            {
               continue;
            }
            var key:String = "man" + id;
            var arrow:Rectangle = marker.arrowOn(_layer);
            var name:Rectangle = marker.nameOn(_layer);
            if(arrow != null)
            {
               // A name stands right over its own arrow: what reaches up into its place is not in its way there.
               if(name != null && arrow.top < name.bottom && arrow.bottom > name.bottom)
               {
                  arrow.top = name.bottom;
               }
               blocks.push(arrow);
            }
            if(name != null)
            {
               ofTheMission = ofTheMission || marker.tagged;
               names.push({key:key,rank:marker.tagged ? 2 : 3,home:name,marker:marker});
            }
         }
         if(!ofTheMission)
         {
            for each(var one:Object in names)
            {
               one.marker.moveName(0,0,1);
            }
            _layout.clear();
            return;
         }
         items = items.concat(names);
         _layout.place(items,blocks,_screen,getTimer());
         for each(var item:Object in items)
         {
            if(item.pin != null)
            {
               item.pin.moveWords(Math.round(item.dx),Math.round(item.dy),item.shown);
            }
            else
            {
               item.marker.moveName(item.dx,item.dy,item.shown);
            }
         }
      }
   }
}
