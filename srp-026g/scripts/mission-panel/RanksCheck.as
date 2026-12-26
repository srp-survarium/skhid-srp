package
{
   import flash.geom.Point;
   import flash.system.ApplicationDomain;

   // The table of ranks of the line with the dart (MissionRanks, docs/notes/mission_panel.md) as the hud movie holds
   // it: every pair of ranks in both orders, the waits, what comes back and what is never told.
   public class RanksCheck
   {
      private static const KINDS:Array = ["grenade","down","breaking","calling","alarm","attacking","noticed"];
      private var _ranksClass:Class;
      private var _claimClass:Class;
      private var _ranks:*;
      private var _fail:Function;

      public function RanksCheck(domain:ApplicationDomain, fail:Function)
      {
         _ranksClass = domain.getDefinition("survarium.mission::MissionRanks") as Class;
         _claimClass = domain.getDefinition("survarium.mission::MissionClaim") as Class;
         _fail = fail;
      }

      public function run() : void
      {
         for each(var first:String in KINDS)
         {
            for each(var second:String in KINDS)
            {
               if(first != second)
               {
                  pair(first,second);
               }
            }
         }
         sameRank();
         waits();
         standing();
         falls();
      }

      // `first` happens, `second` a tenth of a second on: the higher has the line at once, and keeps it; once it is
      // gone, only what is still true comes back.
      private function pair(first:String, second:String) : void
      {
         var higher:String = KINDS.indexOf(first) < KINDS.indexOf(second) ? first : second;
         var lower:String = higher == first ? second : first;
         var both:Boolean = higher == "down" && lower == "breaking";
         var name:String = first + " then " + second;
         _ranks = new _ranksClass();
         happens(first,0);
         _ranks.rows(0);
         happens(second,100);
         shows(name,100,both ? [higher,lower] : [higher]);
         shows(name + ", read",1700,both ? [higher,lower] : [higher]);
         var lasts:Boolean = higher == "breaking" || higher == "calling";
         var end:Number = lasts || higher == "down" ? 2000 : 4500;
         if(lasts)
         {
            _ranks.stand(higher,null);
         }
         else if(higher == "down")
         {
            _ranks.up(1);
         }
         var back:Boolean = lower == "down" || lower == "breaking" || lower == "calling"
            || lower == "alarm" && end < 3000;
         shows(name + ", the higher gone",end,back ? [lower] : []);
      }

      private function sameRank() : void
      {
         _ranks = new _ranksClass();
         happens("noticed",0);
         _ranks.rows(0);
         happens("searching",100);
         shows("a newer of its rank before the first is read",100,["noticed"]);
         happens("searching",1600);
         shows("and after",1600,["searching"]);
         _ranks = new _ranksClass();
         happens("grenade",0);
         _ranks.rows(0);
         happens("grenade",100,"Second");
         var rows:Array = _ranks.rows(100);
         check("a second grenade takes the line at once",rows.length == 1 && rows[0].who[0].name == "Second");
         _ranks = new _ranksClass();
         happens("alarm",0);
         _ranks.rows(0);
         happens("alarm",100,"Second");
         rows = _ranks.rows(100);
         check("a second alarm waits until the first is read",rows.length == 1 && rows[0].who[0].name != "Second");
         rows = _ranks.rows(1600);
         check("and then has the line",rows.length == 1 && rows[0].who[0].name == "Second");
      }

      private function waits() : void
      {
         _ranks = new _ranksClass();
         happens("grenade",0);
         _ranks.rows(0);
         happens("alarm",2000);
         shows("an alarm waits a little",4500,["alarm"]);
         _ranks = new _ranksClass();
         happens("grenade",0);
         _ranks.rows(0);
         happens("alarm",100);
         _ranks.rows(100);
         shows("but no longer than that",4500,[]);
      }

      private function standing() : void
      {
         _ranks = new _ranksClass();
         happens("breaking",0);
         shows("what stands shows for as long as it goes on",60000,["breaking"]);
         _ranks.stand("breaking",null);
         shows("and no longer",60001,[]);
         happens("calling-help",70000);
         happens("calling",70000);
         _ranks.stand("calling",null);
         shows("the short line of a call goes with the standing one",70100,[]);
         happens("breaking",80000);
         _ranks.clear();
         shows("another match",80001,[]);
      }

      private function falls() : void
      {
         _ranks = new _ranksClass();
         happens("down",0);
         _ranks.rows(0);
         _ranks.down(claim("down","Marta",2),100);
         var rows:Array = _ranks.rows(100);
         check("a second mate joins the fall's line",rows.length == 1 && rows[0].who.length == 2);
         _ranks.up(1);
         rows = _ranks.rows(200);
         check("the one who is up leaves it",rows.length == 1 && rows[0].who.length == 1 && rows[0].who[0].place == 2);
         happens("noticed",5000);
         _ranks.rows(5000);
         happens("down",5100);
         shows("a fall takes the line from lesser news",5100,["down"]);
         check("only a fall is told in a talk",_ranks.rows(5200,true)[0].kind == "down");
      }

      private function claim(kind:String, name:String, place:int = 0) : *
      {
         var made:* = new _claimClass(kind,name,new Point(1,1),"",0);
         made.who[0].place = place;
         return made;
      }

      private function happens(kind:String, at:Number, name:String = "First") : void
      {
         if(kind == "down")
         {
            _ranks.down(claim(kind,name,1),at);
         }
         else if(kind == "breaking" || kind == "calling")
         {
            _ranks.stand(kind,claim(kind,name));
         }
         else
         {
            _ranks.tell(claim(kind,name),at);
         }
      }

      private function shows(what:String, at:Number, wanted:Array) : void
      {
         var got:String = _ranks.rows(at).map(function(one:*, i:int, all:Array) : String { return one.kind; }).join("+");
         check(what + " (\"" + got + "\", wanted \"" + wanted.join("+") + "\")",got == wanted.join("+"));
      }

      private function check(what:String, holds:Boolean) : void
      {
         if(!holds)
         {
            _fail("ranks: " + what);
         }
      }
   }
}
