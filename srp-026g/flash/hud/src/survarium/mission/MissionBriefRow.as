package survarium.mission
{
   import survarium.data.LocalizationData;

   // One row of a brief: a grey word (where, who, time, pay) and what the mission says to it.
   public class MissionBriefRow
   {
      private static const WORDS:Object = {
         where:"st_srp_hud_brief_where",who:"st_srp_hud_brief_who",time:"st_srp_hud_brief_time",
         pay:"st_srp_hud_brief_pay"};
      // What the panel words itself, from a number.
      private static const COUNTED:Object = {
         time:"st_srp_hud_brief_time_value",pay:"st_srp_hud_brief_pay_value"};

      private var _word:String;
      private var _text:String;

      public static function isWord(word:String) : Boolean
      {
         return WORDS.hasOwnProperty(word);
      }

      public static function isCounted(word:String) : Boolean
      {
         return COUNTED.hasOwnProperty(word);
      }

      // `word`: isWord.
      public function MissionBriefRow(word:String, text:String)
      {
         _word = word;
         _text = text;
      }

      // `word`: isCounted. `count`: minutes, silver.
      public static function counted(word:String, count:int) : MissionBriefRow
      {
         return new MissionBriefRow(word,LocalizationData.format(COUNTED[word],grouped(String(count))));
      }

      public function get word() : String
      {
         return LocalizationData.getName(WORDS[_word]);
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
