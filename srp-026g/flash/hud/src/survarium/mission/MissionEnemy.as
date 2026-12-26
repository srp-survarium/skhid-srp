package survarium.mission
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.geom.Point;
   import flash.geom.Rectangle;

   // What an enemy does, or that a mate has fallen, over where the captions stand (over a talk): a dart to the place,
   // which turns as the player turns, his name (an enemy's in the kill list's red, a fallen mate's in orange) and what
   // he does in white, with a small mark where the place is a floor above or below. Which of them stand there is
   // MissionRanks'; there are two rows at the most. While the chat's lines show under them the rows wait over those.
   public class MissionEnemy extends Sprite
   {
      private var _letters:MissionLetters;
      private var _ranks:MissionRanks = new MissionRanks();
      private var _rows:Array;
      private var _screenWidth:Number = 0;
      private var _player:Point = new Point();
      private var _heading:Number = 0;
      private var _talking:Boolean = false;
      private var _tall:Number = 0;
      // The room between the chat's lines and the lowest row's letters.
      private static const CHAT_GAP:Number = 16;
      private var _chatLines:DisplayObject = null;
      // The highest the chat's lines have reached while rows show, so that no row comes down as a line fades.
      private var _chatTop:Number = NaN;

      public function MissionEnemy(letters:MissionLetters)
      {
         _letters = letters;
         _rows = [new MissionEnemyRow(letters),new MissionEnemyRow(letters)];
         addChild(_rows[0]);
         addChild(_rows[1]);
         visible = false;
      }

      // The dictionary key of what he does; null for a kind it does not know.
      public static function words(kind:String) : String
      {
         switch(kind)
         {
            case "alarm": return "st_srp_hud_enemy_alarm";
            case "grenade": return "st_srp_hud_enemy_grenade";
            case "noticed": return "st_srp_hud_enemy_noticed";
            case "searching": return "st_srp_hud_enemy_searching";
            case "calmed": return "st_srp_hud_enemy_calmed";
            case "holding": return "st_srp_hud_enemy_holding";
            case "falling-back": return "st_srp_hud_enemy_falling_back";
            case "attacking": return "st_srp_hud_enemy_attacking";
            case "calling-help": return "st_srp_hud_enemy_calling_help";
         }
         return null;
      }

      // `kind` is one of `words`'; `x` and `z`: where he is, in the world's metres.
      public function tell(kind:String, name:String, x:Number, z:Number, now:int) : void
      {
         _ranks.tell(new MissionClaim(kind,name,new Point(x,-z)),now);
      }

      // `kind` (`breaking` or `calling`) goes on at x, z, told anew as it changes. `words`: the mission's, "" for
      // the panel's own. `height`: 1 a floor above the player, -1 below, else 0.
      public function stand(kind:String, name:String, words:String, x:Number, z:Number, height:int) : void
      {
         _ranks.stand(kind,new MissionClaim(kind,name,new Point(x,-z),words,height));
      }

      public function standsNoMore(kind:String) : void
      {
         _ranks.stand(kind,null);
      }

      // A mate has fallen at this place, at `at` on the minimap's plane (null: not known where, so no dart).
      public function mateDown(place:int, name:String, at:Point, now:int) : void
      {
         var claim:MissionClaim = new MissionClaim("down",name,at);
         claim.who[0].place = place;
         _ranks.down(claim,now);
      }

      public function mateUp(place:int) : void
      {
         _ranks.up(place);
      }

      public function place(screenWidth:Number) : void
      {
         _screenWidth = screenWidth;
      }

      // Where the player is on the minimap's plane and which way he looks, as the game tells the maps.
      public function face(x:Number, y:Number, heading:Number) : void
      {
         _player = new Point(x,y);
         _heading = heading;
         for each(var row:MissionEnemyRow in _rows)
         {
            row.turn(_player,_heading);
         }
      }

      // The room the lines take over their foot.
      public function get tall() : Number
      {
         return visible ? _tall : 0;
      }

      // While the player talks only a mate's fall is told.
      public function set talking(value:Boolean) : void
      {
         _talking = value;
      }

      public function clear() : void
      {
         _ranks.clear();
         visible = false;
      }

      public function set chatLines(value:DisplayObject) : void
      {
         _chatLines = value;
      }

      // What an enemy does goes; a fall's line stays, and what stands comes back after the talk.
      public function clearEnemy() : void
      {
         _ranks.clearEnemy();
      }

      // The frame at `now`, its foot at `foot`; false once there is nothing to show.
      // `overTalk`: the foot is a talk's top, over which the chat already stands clear of the rows.
      public function draw(now:int, foot:Number, overTalk:Boolean) : Boolean
      {
         var claims:Array = _ranks.rows(now,_talking);
         var bottom:Number = claims.length > 0 && !overTalk ? overChat(foot) : foot;
         var shown:Boolean = false;
         for(var i:int = 0; i < _rows.length; i++)
         {
            var row:MissionEnemyRow = _rows[i];
            var claim:MissionClaim = i < claims.length ? claims[i] : null;
            var strength:Number = claim != null ? _ranks.strength(claim,now) : 0;
            row.visible = strength > 0;
            if(row.visible)
            {
               row.alpha = strength;
               row.show(claim);
               bottom = row.lay(_screenWidth,bottom);
               row.turn(_player,_heading);
               shown = true;
            }
         }
         visible = shown;
         if(!shown)
         {
            _chatTop = NaN;
         }
         _tall = foot - bottom;
         return shown;
      }

      private function overChat(foot:Number) : Number
      {
         var lines:Rectangle = _chatLines != null ? MissionKeepClear.shownWords(_chatLines) : null;
         if(lines != null)
         {
            var top:Number = globalToLocal(lines.topLeft).y;
            _chatTop = isNaN(_chatTop) ? top : Math.min(_chatTop,top);
         }
         return isNaN(_chatTop) ? foot : Math.min(foot,_chatTop - CHAT_GAP);
      }
   }
}
