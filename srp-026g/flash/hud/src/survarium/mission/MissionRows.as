package survarium.mission
{
   // A list whose rows are told one by one, each with its number and how many there are. It is taken as a
   // whole once every row has come, in place of the list before it.
   public class MissionRows
   {
      private var _coming:Array = [];
      private var _whole:Array = [];

      // The last list that came whole.
      public function get whole() : Array
      {
         return _whole;
      }

      // Row `number` (from 1) of `count`; a count of 0 is a list without rows. Whether a list is whole now.
      public function take(number:int, count:int, row:Object) : Boolean
      {
         if(count > 0 && (number < 1 || number > count))
         {
            return false;
         }
         if(_coming.length != count)
         {
            _coming = new Array(count);
         }
         if(count > 0)
         {
            _coming[number - 1] = row;
         }
         for(var i:int = 0; i < count; i++)
         {
            if(_coming[i] == null)
            {
               return false;
            }
         }
         _whole = _coming;
         _coming = [];
         return true;
      }

      public function clear() : void
      {
         _coming = [];
         _whole = [];
      }
   }
}
