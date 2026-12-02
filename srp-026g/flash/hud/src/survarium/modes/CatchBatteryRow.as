package survarium.modes
{
   import flash.display.Bitmap;
   import flash.display.DisplayObject;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.controls.ResearchUnits;
   import survarium.controls.TopRow;

   // Catch the Battery (mode 19): the lying batteries under the match time, where Artifact Hunt has
   // its artefact and in its look (ArtefactHuntLook.drawPip), side by side as Research's units: a
   // grey circle, the website's battery in it, a ring as far round as the time left before the
   // battery appears at another point, that time under it. A carried battery is not in the row (no
   // team to colour it; the minimaps show its carrier). Drawn from the last update (draw) and the
   // time since it came (tick, every frame).
   public class CatchBatteryRow extends TopRow
   {
      protected static const GAP:Number = 2;

      // A pip a battery: the circle (its first child) and the battery.
      protected var _pips:Array = [];

      // Its time left, under it.
      protected var _times:Array = [];

      protected var _font:TextField;

      protected var _state:CatchBatteryState;

      // `font`: a label of the movie whose embedded font the times take (Artifact Hunt's caption's).
      public function CatchBatteryRow(font:TextField)
      {
         super();
         this._font = font;
         visible = false;
      }

      public function draw(state:CatchBatteryState, now:int) : void
      {
         this._state = state;
         while(this._pips.length < state.batteries.length)
         {
            var pip:Sprite = new Sprite();
            pip.addChild(new Shape());
            pip.addChild(battery());
            addChild(pip);
            this._pips.push(pip);
            var time:TextField = ArtefactHuntLook.text(this._font,16);
            addChild(time);
            this._times.push(time);
         }
         this.tick(now);
      }

      public function clear() : void
      {
         this._state = null;
         visible = false;
      }

      public function tick(now:int) : void
      {
         var s:CatchBatteryState = this._state;
         var count:int = s == null ? 0 : s.batteries.length;
         visible = count > 0;
         for(var i:int = 0; i < this._pips.length; i++)
         {
            var pip:Sprite = this._pips[i];
            var time:TextField = this._times[i];
            pip.visible = i < count;
            time.visible = false;
            if(!pip.visible)
            {
               continue;
            }
            var left:Number = s.leftAt(s.batteries[i],now);
            var circle:Shape = Shape(pip.getChildAt(0));
            pip.x = (i - (count - 1) / 2) * ResearchUnits.SPACING;
            circle.graphics.clear();
            ArtefactHuntLook.drawPip(circle.graphics,ArtefactHuntLook.NOBODY,0.9,s.returning ? left / s.returnWhole : 0);
            if(!s.returning)
            {
               continue;
            }
            var text:String = ResearchUnits.timeText(left);
            if(time.text != text)
            {
               time.text = text;
            }
            time.visible = true;
            time.x = Math.round(pip.x - time.width / 2);
            time.y = Math.round(ArtefactHuntLook.RADIUS + ArtefactHuntLook.RING + GAP);
         }
      }

      // The website's battery marker (CatchBatteryIcon: drawn at twice its size, cut to what it
      // draws), shown at its size, centred on the circle's centre: 22 x 18, every point of it within
      // 12.2 of the centre, clear of the ring at RADIUS 14.
      protected static function battery() : DisplayObject
      {
         var icon:Bitmap = new Bitmap(new CatchBatteryIcon(),"auto",true);
         icon.scaleX = icon.scaleY = 0.5;
         icon.x = -icon.width / 2;
         icon.y = -icon.height / 2;
         return icon;
      }

      override public function get contentBottom() : Number
      {
         var bottom:Number = visible ? ArtefactHuntLook.RADIUS + ArtefactHuntLook.RING : 0;
         for each(var time:TextField in this._times)
         {
            if(time.visible)
            {
               bottom = Math.max(bottom,time.y + time.height);
            }
         }
         return bottom;
      }
   }
}
