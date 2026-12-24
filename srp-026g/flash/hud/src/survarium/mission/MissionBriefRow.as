package survarium.mission
{
   import survarium.data.LocalizationData;

   // One row of a brief: a grey word (where, who, time, pay) and what the mission says to it.
   public class MissionBriefRow
   {
      public static const WORDS:Array = ["where","who","time","pay"];
      // What the panel words itself, from a number.
      public static const COUNTED:Array = ["time","pay"];

      private var _word:String;
      private var _text:String;

      // `word`: one of WORDS.
      public function MissionBriefRow(word:String, text:String)
      {
         _word = word;
         _text = text;
      }

      // `word`: one of COUNTED. `count`: minutes, silver.
      public static function counted(word:String, count:int) : MissionBriefRow
      {
         return new MissionBriefRow(word,LocalizationData.format("st_srp_hud_brief_" + word + "_value",grouped(String(count))));
      }

      public function get word() : String
      {
         return LocalizationData.getName("st_srp_hud_brief_" + _word);
      }

      public function get text() : String
      {
         return _text;
      }

      // "40 000"
      private static function grouped(digits:String) : String
      {
         var split:int = digits.length - 3;
         return split > 0 ? digits.substring(0,split) + " " + digits.substr(split) : digits;
      }
   }
}
