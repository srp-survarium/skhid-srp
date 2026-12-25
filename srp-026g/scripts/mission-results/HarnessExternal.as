package
{
   // The exe's side of ExternalInterface for the mission results' harness: check.sh's test copy of the
   // lobby movie calls this instead (Ruffle has no ExternalInterface). The harness answers.
   public class HarnessExternal
   {
      public static var answer:Function;

      public static function get available() : Boolean
      {
         return true;
      }

      public static function call(functionName:String, ... args) : *
      {
         return answer != null ? answer(functionName,args) : null;
      }

      public static function addCallback(functionName:String, closure:Function) : void
      {
      }
   }
}
