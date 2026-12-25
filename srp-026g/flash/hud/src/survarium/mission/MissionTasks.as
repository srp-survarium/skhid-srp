package survarium.mission
{
   // The tasks the server has told of, each as its last line has it, and in which order they ended.
   public class MissionTasks
   {
      private var _tasks:Array = [];
      // Since when each has not been open, counted in ends: the later, the higher.
      private var _ends:Array = [];
      private var _count:int = 0;

      public function tell(task:MissionTask) : void
      {
         var before:MissionTask = _tasks[task.number];
         if(!task.open && (before == null || before.open))
         {
            _ends[task.number] = ++_count;
         }
         _tasks[task.number] = task;
      }

      public function clear() : void
      {
         _tasks = [];
         _ends = [];
         _count = 0;
      }

      // The task of that number, null where none is told.
      public function task(number:int) : MissionTask
      {
         return number >= 0 && _tasks[number] != undefined ? _tasks[number] : null;
      }

      // The tasks under the present one's name: the open ones in the mission's order, then the failed,
      // then the done ones, the last first. The present task is not among them while it is open: its name
      // stands over them.
      public function listed(present:int) : Array
      {
         var open:Array = [];
         var failed:Array = [];
         var done:Array = [];
         for each(var one:MissionTask in _tasks)
         {
            if(one.open)
            {
               if(one.number != present)
               {
                  open.push(one);
               }
            }
            else
            {
               (one.done ? done : failed).push(one);
            }
         }
         open.sortOn("number",Array.NUMERIC);
         failed.sortOn("number",Array.NUMERIC);
         done.sort(this.laterFirst);
         return open.concat(failed).concat(done);
      }

      private function laterFirst(a:MissionTask, b:MissionTask) : int
      {
         return _ends[b.number] - _ends[a.number];
      }
   }
}
