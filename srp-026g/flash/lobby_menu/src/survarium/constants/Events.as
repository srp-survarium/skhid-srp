package survarium.constants
{
   public class Events
   {
      
      public static const NEW_ITEMS_COUNT_CHANGED:String = "newItemsCountChanged";
      
      public static const RENAME:String = "rename";

      // an inventory tile's rename icon clicked (item-names.md)
      public static const ITEM_RENAME:String = "itemRename";
      
      public static const SKILL_UPDATE:String = "skillUpdate";
      
      // A right click on a skill with points: CharWindow takes one back or refuses.
      public static const SKILL_TAKE_BACK:String = "skillTakeBack";

      public static const SHOW_ANTISKILLS:String = "showAntiskills";
      
      public static const HIDE_ANTISKILLS:String = "hideAntiskills";
      
      public static const OPEN_MODIFIERS:String = "open_modifiers";
      
      public static const DROPED_IN:String = "dropedIn";
      
      public static const DROP_IN:String = "dropIn";
      
      public static const SHOW_PLAYER_INFO:String = "showPlayerInfo";
      
      public static const PROFILE_SELECTED:String = "profileSelected";
      
      public static const CRAFFT_ITEM:String = "craft_item";
      
      public static const SELL:String = "sell";
      
      public static const BUY:String = "buy";
      
      public static const TUTORIAL_COMPLETE:String = "tutorialComplete";
      
      public static const SUBSYSTEM_USER_ACTIVATED:String = "subsystemUserActivated";
      
      public static const SUBSYSTEM_USER_DEACTIVATED:String = "subsystemUserDeactivated";
      
      public static const SUBSYSTEM_ACTIVATED:String = "subsystemActivated";
      
      public static const SUBSYSTEM_DEACTIVATED:String = "subsystemDeactivated";
      
      public static const SUBSYSTEM_ENABLED:String = "subsystemEnabled";
      
      public static const SUBSYSTEM_DISABLED:String = "subsystemDisabled";
      
      public function Events()
      {
         super();
      }
   }
}

