package survarium.mission
{
   import survarium.data.LocalizationData;

   // What stands beside the crosshair in a mission: what the use key does at what the player looks at, or
   // why it does nothing. A use that takes time shows how far it has come while the key is held.
   public class MissionPrompt
   {
      // The panel's text of each kind; "own" and "needs" have a place in it for the mission's words.
      private static const TEXTS:Object = {
         talk:"st_srp_hud_use_talk",wait:"st_srp_hud_use_wait",follow:"st_srp_hud_use_follow",
         lead:"st_srp_hud_use_lead",take:"st_srp_hud_use_take",give:"st_srp_hud_use_give",
         open:"st_srp_hud_use_open",close:"st_srp_hud_use_close",untie:"st_srp_hud_use_untie",
         repair:"st_srp_hud_use_repair",locked:"st_srp_hud_use_locked",own:"st_srp_hud_use_own",
         needs:"st_srp_hud_use_needs"};

      public static const NONE:MissionPrompt = new MissionPrompt("","",0);

      private var _kind:String;
      private var _words:String;
      // How long the key is held for it (ms), 0 for a press; and since when it is.
      private var _hold:int;
      private var _heldSince:Number = NaN;

      public static function isKind(word:String) : Boolean
      {
         return TEXTS.hasOwnProperty(word);
      }

      // `kind`: isKind.
      public function MissionPrompt(kind:String, words:String, hold:int)
      {
         _kind = kind;
         _words = words;
         _hold = hold;
      }

      public function equals(other:MissionPrompt) : Boolean
      {
         return _kind == other._kind && _words == other._words && _hold == other._hold;
      }

      public function hold(now:int) : void
      {
         _heldSince = _hold > 0 ? now : NaN;
      }

      public function letGo() : void
      {
         _heldSince = NaN;
      }

      public function get held() : Boolean
      {
         return !isNaN(_heldSince);
      }

      // How much of the hold is done, in percent; 0 while the key is not held.
      public function done(now:int) : int
      {
         return held ? Math.min(100,(now - _heldSince) / _hold * 100) : 0;
      }

      // "" for NONE.
      public function text(now:int) : String
      {
         if(this.done(now) > 0)
         {
            return LocalizationData.format("st_srp_hud_use_progress",this.done(now));
         }
         return isKind(_kind) ? LocalizationData.format(TEXTS[_kind],_words) : "";
      }
   }
}
