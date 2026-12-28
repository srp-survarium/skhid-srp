package survarium.mission
{
   // A list told row by row in its order: row 1 begins it, and each next one is the next of as many. It is
   // there once every row has come; a row out of its order takes away what has come.
   public class MissionRows
   {
      private var _rows:Array = [];
      private var _count:int = 0;

      // Every row, none while some are still to come.
      public function get whole() : Array
      {
         return _rows.length == _count ? _rows : [];
      }

      // Row `number` (from 1) of `count`.
      public function take(number:int, count:int, row:Object) : void
      {
         if(number == 1)
         {
            _rows = [];
            _count = count;
         }
         if(number == _rows.length + 1 && number <= count && count == _count)
         {
            _rows.push(row);
         }
         else
         {
            clear();
         }
      }

      public function clear() : void
      {
         _rows = [];
         _count = 0;
      }
   }
}
