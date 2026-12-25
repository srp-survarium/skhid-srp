package survarium.mission
{
   // The notes of Tab's page: which there are, in what order they stand, which of them is open, and which
   // this player has read. Their rows are "Task" and then the notes, the newest first and those whose task
   // is done last; more than a page holds stand on pages, each with "Task" as its first row.
   public class MissionNotes
   {
      // With more notes than this there are pages, of so many notes each.
      private static const ALL_ON_ONE:int = 8;
      private static const PER_PAGE:int = 7;
      // A note is read once it has been open for so long (ms).
      private static const READ_MS:int = 1000;
      // The number of no note: "Task" is open, or nothing was found.
      private static const NONE:int = -1;

      // The newest first.
      private var _notes:Array = [];
      private var _read:Object = {};
      private var _open:int = NONE;
      // The note found last since Tab was shown.
      private var _fresh:int = NONE;
      // Since when the open note has been looked at, and which that was.
      private var _since:Number = NaN;
      private var _looked:int = NONE;

      public function get count() : int
      {
         return _notes.length;
      }

      public function note(number:int) : MissionNote
      {
         for each(var note:MissionNote in _notes)
         {
            if(note.number == number)
            {
               return note;
            }
         }
         return null;
      }

      // A new one is the newest; one that is known keeps its place.
      public function tell(told:MissionNote) : void
      {
         for(var i:int = 0; i < _notes.length; i++)
         {
            if(MissionNote(_notes[i]).number == told.number)
            {
               _notes[i] = told;
               return;
            }
         }
         _notes.unshift(told);
      }

      // A restart has taken it back.
      public function take(number:int) : void
      {
         _notes = _notes.filter(function(note:MissionNote, index:int, all:Array) : Boolean
         {
            return note.number != number;
         });
         delete _read[number];
         if(_open == number)
         {
            _open = NONE;
         }
      }

      public function found(number:int) : void
      {
         _fresh = number;
      }

      // Tab is shown: on the note found since the last time, else on the task.
      public function shown() : void
      {
         _open = note(_fresh) != null ? _fresh : NONE;
         _fresh = NONE;
      }

      // The open note, null on the task.
      public function get open() : MissionNote
      {
         return note(_open);
      }

      public function isRead(note:MissionNote) : Boolean
      {
         return _read[note.number] == true;
      }

      // Tab shows at `now`: the open note is read after a while. True in the frame in which it becomes so.
      public function look(now:Number) : Boolean
      {
         if(_looked != _open || isNaN(_since))
         {
            _looked = _open;
            _since = now;
         }
         if(!awaitsReading || now - _since < READ_MS)
         {
            return false;
         }
         _read[_open] = true;
         return true;
      }

      // Tab does not show.
      public function away() : void
      {
         _since = NaN;
      }

      public function get awaitsReading() : Boolean
      {
         return open != null && !isRead(open);
      }

      // The mark goes on by so many rows, around the list and from page to page.
      public function turn(steps:int) : void
      {
         var rows:Array = this.listed;
         var all:int = rows.length + 1;
         var at:int = ((rows.indexOf(open) + 1 + steps) % all + all) % all;
         _open = at == 0 ? NONE : MissionNote(rows[at - 1]).number;
      }

      // Row `number` (from 1) of the page one sees.
      public function pick(number:int) : void
      {
         var rows:Array = this.onPage;
         if(number == 1)
         {
            _open = NONE;
         }
         else if(number >= 2 && number <= rows.length + 1)
         {
            _open = MissionNote(rows[number - 2]).number;
         }
      }

      // In the order in which they stand.
      public function get listed() : Array
      {
         return _notes.filter(isOpenTask).concat(_notes.filter(isDoneTask));
      }

      public function get pages() : int
      {
         return _notes.length > ALL_ON_ONE ? Math.ceil(_notes.length / PER_PAGE) : 1;
      }

      // The page of the open note, from 0; the task's is the first.
      public function get page() : int
      {
         return this.pages > 1 && open != null ? this.listed.indexOf(open) / PER_PAGE : 0;
      }

      // The notes of the page one sees.
      public function get onPage() : Array
      {
         return this.pages > 1 ? this.listed.slice(this.page * PER_PAGE,(this.page + 1) * PER_PAGE) : this.listed;
      }

      // A note of another page is not read yet.
      public function get unreadElsewhere() : Boolean
      {
         var seen:Array = this.onPage;
         return _notes.some(function(note:MissionNote, index:int, all:Array) : Boolean
         {
            return !isRead(note) && seen.indexOf(note) < 0;
         });
      }

      public function clear() : void
      {
         _notes = [];
         _read = {};
         _open = _fresh = _looked = NONE;
         _since = NaN;
      }

      private function isOpenTask(note:MissionNote, index:int, all:Array) : Boolean
      {
         return !note.done;
      }

      private function isDoneTask(note:MissionNote, index:int, all:Array) : Boolean
      {
         return note.done;
      }
   }
}
