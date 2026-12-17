package survarium.modes
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.controls.ResearchUnits;
   import survarium.controls.TopRow;

   // Catch the Artifact (mode 19): the lying artefacts under the match time, where Artifact Hunt has
   // its artefact and in its look, side by side as Research's units: Artifact Hunt's circle with its
   // artefact's orb in it (ArtefactHuntLook.drawPip, drawOrb: its row's own picture), a ring as far
   // round as the time left before the artefact appears at another point, that time under it. A
   // carried artefact is not in the row (no team to colour it; the minimaps show its carrier). Drawn
   // from the last update (draw) and the time since it came (tick, every frame).
   public class CatchBatteryRow extends TopRow
   {
      protected static const GAP:Number = 2;

      // A pip an artefact: the circle and the orb (its first child).
      protected var _pips:Array = [];

      // Its time left, under it.
      protected var _times:Array = [];

      // The part of its ring it was last drawn with (NaN none yet): a redraw tessellates the shape
      // anew, so it is drawn only when that changes (#3629).
      protected var _drawn:Array = [];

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
            addChild(pip);
            this._pips.push(pip);
            this._drawn.push(NaN);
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

      // Every HUD frame: each write only when it changes what shows (#3629); the places are whole
      // pixels, read back as written.
      public function tick(now:int) : void
      {
         var s:CatchBatteryState = this._state;
         var count:int = s == null ? 0 : s.batteries.length;
         if(visible != count > 0)
         {
            visible = count > 0;
         }
         for(var i:int = 0; i < this._pips.length; i++)
         {
            var pip:Sprite = this._pips[i];
            var time:TextField = this._times[i];
            var shown:Boolean = i < count;
            if(pip.visible != shown)
            {
               pip.visible = shown;
            }
            var timed:Boolean = shown && s.returning;
            if(time.visible != timed)
            {
               time.visible = timed;
            }
            if(!shown)
            {
               continue;
            }
            var left:Number = s.leftAt(s.batteries[i],now);
            var x:Number = (i - (count - 1) / 2) * ResearchUnits.SPACING;
            if(pip.x != x)
            {
               pip.x = x;
            }
            var part:Number = s.returning ? left / s.returnWhole : 0;
            if(part != this._drawn[i])
            {
               var circle:Shape = Shape(pip.getChildAt(0));
               circle.graphics.clear();
               ArtefactHuntLook.drawPip(circle.graphics,ArtefactHuntLook.NOBODY,0.9,part);
               ArtefactHuntLook.drawOrb(circle.graphics,ArtefactHuntLook.RADIUS * 0.62,true);
               this._drawn[i] = part;
            }
            if(!timed)
            {
               continue;
            }
            var text:String = ResearchUnits.timeText(left);
            if(time.text != text)
            {
               time.text = text;
            }
            x = Math.round(pip.x - time.width / 2);
            if(time.x != x)
            {
               time.x = x;
            }
            var y:Number = Math.round(ArtefactHuntLook.RADIUS + ArtefactHuntLook.RING + GAP);
            if(time.y != y)
            {
               time.y = y;
            }
         }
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
