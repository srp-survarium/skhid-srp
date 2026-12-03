package survarium.modes
{
   import flash.text.TextField;
   import survarium.controls.TopRow;
   import survarium.data.LocalizationData;

   // Arms Race (mode 20, docs/notes/arms-race.md "The player's screens"): one line under the match
   // time, where Catch the Artifact has its artefacts: the viewed player's rung and what is left on it,
   // "7/16 · 1 kill", "7/16 · 2 kills", "16/16 · battery" (st_srp_hud_arms_race_*). From the last
   // root.arms_race_update (draw); hidden for rung 0 (no player viewed) and another mode (clear).
   public class ArmsRaceRow extends TopRow
   {
      public static const RUNGS:int = 16;

      protected var _line:TextField;

      // `font`: a label of the movie whose embedded font the line takes (Artifact Hunt's caption's).
      public function ArmsRaceRow(font:TextField)
      {
         super();
         this._line = ArtefactHuntLook.text(font,16);
         addChild(this._line);
         visible = false;
      }

      // `rung` 1 to RUNGS (the last the battery), `togo` the kills left on it (1 or 2); anything
      // else hides the line.
      public function draw(rung:int, togo:int) : void
      {
         var text:String = ArmsRaceRow.text(rung,togo);
         visible = text != null;
         this._line.visible = visible;
         if(text != null && this._line.text != text)
         {
            this._line.text = text;
         }
         this._line.x = Math.round(-this._line.width / 2);
         this._line.y = 0;
      }

      public function clear() : void
      {
         visible = false;
         this._line.visible = false;
      }

      // The line for a rung and the kills left on it; null outside the domains.
      public static function text(rung:int, togo:int) : String
      {
         if(rung == RUNGS && togo == 1)
         {
            return LocalizationData.getName("st_srp_hud_arms_race_battery");
         }
         if(rung < 1 || rung >= RUNGS)
         {
            return null;
         }
         if(togo == 1)
         {
            return LocalizationData.format("st_srp_hud_arms_race_kill",String(rung));
         }
         if(togo == 2)
         {
            return LocalizationData.format("st_srp_hud_arms_race_kills",String(rung),String(togo));
         }
         return null;
      }

      override public function get contentBottom() : Number
      {
         return visible ? this._line.y + this._line.height : 0;
      }
   }
}
