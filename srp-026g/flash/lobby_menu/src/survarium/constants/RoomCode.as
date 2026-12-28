package survarium.constants
{
   // A room request's answer (the server's RoomCode); PIN_NOT_4_DIGITS is the movie's own.
   public class RoomCode
   {
      
      public static const PIN_NOT_4_DIGITS:int = -1;
      
      public static const NONE:int = 0;
      
      public static const UNKNOWN:int = 2;
      
      public static const WRONG_PIN:int = 3;
      
      public static const FULL:int = 4;
      
      public static const IN_MATCH:int = 5;
      
      public static const TOO_MANY:int = 6;
      
      public static const OUTDATED:int = 7;
      
      public static const BAD:int = 8;
      
      public static const MAINTENANCE:int = 9;
      
      public static const KICKED:int = 10;
      
      public static const CLAN_TEAM:int = 11;
      
      public static const GEAR_TOO_HIGH:int = 12;
      
      public static const KIT_UNFIT:int = 13;
      
      // "Switch and enter": the preset could not be applied (presets.md).
      public static const PRESET_REFUSED:int = 14;
      
      // The kit a match would take can not play: Play and Join refused at
      // the door. Not shown: the buttons are greyed by the same rule
      // (presets.md, the owner's of 2026-10-23).
      public static const KIT_CANT_PLAY:int = 15;
      public static const PUBLIC_CREATE:int = 16;
      
      // A squad member who is not its leader goes into no room on its own:
      // its leader's Play, Join or Queue takes it (squads.md). Its buttons
      // are greyed by the same rule (LocalPlayerProfile.squadSoldier).
      public static const SQUAD_LEADER:int = 17;
      
      // Why a room's match did not start (18, 19, 21 to 23), or no room with
      // bots is made (20); 18, 20, 22 and 23 come with numbers
      // (`X;<a>;<b>`): the matches with bots that run and the most, the
      // seconds left, the members who can play and the fewest that the match
      // needs or the most that its mission takes.
      public static const BOTS_AT_LIMIT:int = 18;
      
      public static const BOTS_NOT_READY:int = 19;
      
      public static const BOTS_PAUSE:int = 20;
      
      public static const NOT_MADE:int = 21;
      
      public static const TOO_FEW:int = 22;
      
      public static const TOO_MANY_FOR_MISSION:int = 23;
      
      public function RoomCode()
      {
         super();
      }
   }
}
