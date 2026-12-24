package survarium.constants
{
   // A match's game mode (docs/notes/modes_maps.md).
   public class GameMode
   {
      
      // batteries ("Protective device")
      public static const GATHER_VICTORY_ITEMS:int = 2;
      
      // timed batteries with chargers
      public static const VICTORY_ITEMS_SPAWN:int = 3;
      
      public static const TEAM_DEATHMATCH:int = 4;
      
      // Research: capture the research units (docs/notes/research_mode.md)
      public static const RESEARCH:int = 5;
      
      // Blackout ("Protective device: blackout", docs/notes/blackout.md): the lobby's own mode, its
      // matches the plain battery mode with no interface but the players' markers
      public static const BLACKOUT:int = 6;
      public static const FACTION_WARS:int = 21;
      
      // Free for all: everyone for themselves, most kills wins (docs/notes/ffa.md); 7 is kept for
      // another mode
      public static const FREE_FOR_ALL:int = 8;
      public static const FREEZE_TAG:int = 12;
      
      // Artifact Hunt: bring the one artefact to your base, first to 5 (docs/notes/artefact_hunt.md)
      public static const ARTEFACT_HUNT:int = 13;

      // Catch the Artifact: everyone for themselves, the first to hold an artefact for 3:00 in all
      // wins (docs/notes/catch-the-battery.md); 14 to 18 are the free-for-all's twists' lobby modes
      public static const CATCH_THE_BATTERY:int = 19;

      // Arms Race: everyone for themselves up a ladder of 15 guns, two kills each, then one kill
      // with the battery wins (docs/notes/arms-race.md)
      public static const ARMS_RACE:int = 20;

      // A mission: a squad and the server's bodies, on maps of its own (docs/notes/mission_maps.md)
      public static const MISSION:int = 200;
      
      public function GameMode()
      {
         super();
      }
   }
}
