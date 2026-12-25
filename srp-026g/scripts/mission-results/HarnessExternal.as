package
{
   import flash.display.DisplayObjectContainer;

   // What the game has and Ruffle has not, for the mission results' harness: check.sh's test copy of the lobby
   // movie calls this instead. The exe's side of ExternalInterface, which the harness answers, and Scaleform's
   // removeChildren, which throws where Ruffle's does nothing.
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

      public static function removeChildren(box:DisplayObjectContainer) : void
      {
         if(box.numChildren == 0)
         {
            throw new RangeError("Error #2006: The supplied index is out of bounds.",2006);
         }
         box.removeChildren();
      }
   }
}
