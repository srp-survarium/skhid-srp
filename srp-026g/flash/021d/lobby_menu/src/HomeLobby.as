package
{
   // Inherit the game's callback surface, including all remaining secondary pages.
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import survarium.controls.InlineKitName;
   import survarium.controls.Message;
   import survarium.messages.MessageBuy;
   import flash.geom.Rectangle;
   import survarium.item.ItemDetailsView;
   import survarium.controls.EquipmentKeys;

   public class HomeLobby extends LobbyMenu
   {
      public function HomeLobby()
      {
         super();
         Message.registerMessage("ask",MessageBuy);
         ItemDetailsView.weaponKeys = EquipmentKeys;
         squadList.background.scale9Grid = new Rectangle(6,40,90,205);
         squadList.overlay.visible = false;
         squadList.list.x = 13;
         squadList.textFieldLabel.x = 10;
         squadList.searchComponent.x = 104;
         squadList.htntArea.x = 12;
         squadList.lockIcon.x = 39;
         squadList.border.x = 102;
         squadList.arrow.x = 110;
         // Keep its data receiver for the mission window, off the stage.
         if(questList.parent == this) removeChild(questList);
         profileSelector.y = 858;
         profileSelector.selectedTabGlow.alpha = 0;
         stage.addEventListener(Event.RESIZE,alignControls,false,-2);
         alignControls();
      }

      // The scene extends into both margins. Layout positions the windows and
      // their children in the same centred coordinate system as the header.
      private function alignControls(e:Event = null) : void
      {
         var inset:int = Math.round((MainScene.stageWidth - 1920) / 2);
         squadList.layoutData.alignV = "top";
         squadList.layoutData.offsetV = 110;
         squadList.layoutData.offsetH = inset;
         notificationList.layoutData.offsetH = -20 - inset;
         notificationListTemp.layoutData.offsetH = -40 - inset;
         friendsMenu.layoutData.offsetH = 55 + inset;
         player_profile.layoutData.offsetH = 112 + inset;
         inventory_list.layoutData.offsetH = charWindow.layoutData.offsetH = -112 - inset;
         clanWindow.layoutData.offsetH = -112 - inset;
         questWindow.layoutData.alignH = "left";
         questWindow.layoutData.offsetH = 335 + inset;
         questWindow.layoutData.offsetV = 185;
         MainScene.layout.reflow();
         // The invite list has no layoutData. LobbyMenu last moved it before reflow.
         invitesContainer.x = squadList.x;
         invitesContainer.y = squadList.y + squadList.background.height + 10;
      }

      // Both the pencil and the context menu arrive here. Capture the kit
      // index before the account can redraw its tabs.
      override protected function showProfileRename(value:Object) : void
      {
         var index:int = value.profileId;
         var tab:SrvPlayerProfileTab = profileSelector.tabPage.container.getChildAt(index) as SrvPlayerProfileTab;
         if(!tab || !tab.enabled) return;
         new InlineKitName(profileSelector,tab,180,value.profileName,false,function(text:String):void
         {
            ExternalInterface.call("profile_rename",index,text);
         });
      }

      override public function set_daily_bonus_data(value:Object) : void
      {
      }

      override public function show_daily_reward_window(value:Boolean = true) : void
      {
      }
   }
}
