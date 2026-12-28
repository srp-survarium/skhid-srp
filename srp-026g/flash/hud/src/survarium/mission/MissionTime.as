package survarium.mission
{
   // What is left of the mission's time. It runs down by itself, or stands; it is NaN where the server
   // has told none.
   public class MissionTime
   {
      // The state's word in a line of the server.
      public static const RUNS:String = "r";
      public static const STANDS:String = "s";

      // The panel warns when so much is left (ms), in the words of that key; the last warning first.
      private static const WARNINGS:Array = [{at:60000,key:"st_srp_hud_time_left_one_minute"},
         {at:300000,key:"st_srp_hud_time_left_five_minutes"}];

      private var _left:Number = NaN;
      private var _toldAt:int = 0;
      private var _runs:Boolean = false;
      // What was left when a warning was last looked for.
      private var _seen:Number = NaN;

      public function tell(ms:int, runs:Boolean, now:int) : void
      {
         _left = ms;
         _toldAt = now;
         _runs = runs;
      }

      public function runs(now:int) : Boolean
      {
         return _runs && left(now) > 0;
      }

      public function left(now:int) : Number
      {
         return _runs ? Math.max(0,_left - (now - _toldAt)) : _left;
      }

      // The key of the warning that has come due since the last call, "" for none.
      public function warning(now:int) : String
      {
         var before:Number = _seen;
         _seen = left(now);
         for each(var one:Object in WARNINGS)
         {
            if(before > one.at && _seen <= one.at)
            {
               return one.key;
            }
         }
         return "";
      }
   }
}
