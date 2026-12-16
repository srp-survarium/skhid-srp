package
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import scaleform.clik.controls.TextInput;
   import survarium.clan.CreateClanWindow;
   import survarium.constants.ClanState;
   import survarium.Util;

   public dynamic class CreateClanWindow extends survarium.clan.CreateClanWindow
   {
      public var sheet:MovieClip;
      public var lowerEdge:MovieClip;
      public var roster:MovieClip;
      public var notice:TextField;
      private var upperMask:Sprite;

      public function CreateClanWindow()
      {
         super();
         // Only the reservation needs a shorter sheet. Clip the top and the
         // last few pixels separately so the metal and corners do not warp.
         upperMask = clip(0,346);
         lowerEdge.y -= 538;
         lowerEdge.mask = clip(346,16);
         sheet.mask = upperMask;
         sheet.mouseChildren = lowerEdge.mouseChildren = roster.mouseChildren = false;

         caption(textFieldLabel,360,26,"center");
         caption(textFieldClanName,275,19);
         caption(textFieldAbbreviation,237,19);
         caption(textFieldAbbreviationInfo,237,15);
         caption(textFieldInfo1,535,22);
         caption(textFieldInfo2,534,17);
         textFieldInfo2.multiline = textFieldInfo2.wordWrap = true;
         textFieldInfo2.height = 92;
         caption(textFieldStatus,181,19);
         caption(textFieldRegister,105,16);
         textFieldRegister.height = 47;
         caption(textFieldCostValue,159,16);
         caption(notice,534,16,"center");
         notice.text = "";
         notice.textColor = 0xffba93;
         notice.y = 171;
         // Both inputs are live controls. The typed tag needs no decorative
         // brackets to move across the caret as its text changes.
         textFieldBrackets.alpha = textFieldBrackets2.alpha = 0;
         entry(textInputClanName,30);
         entry(textInputClanAbbreviation,6);
         searchComponent.textInput.textSize = 17;
         clanInvitesList.itemRendererName = "SrvClanInviteRenderer";
         clanInvitesList.rowHeight = 36;
         clanInvitesList.scrollBar = "SrvScrollBar";
         clanInvitesList.wrapping = "normal";
      }

      private function clip(top:int, h:int) : Sprite
      {
         var region:Sprite = new Sprite();
         region.mouseEnabled = region.mouseChildren = false;
         region.graphics.beginFill(0);
         region.graphics.drawRect(0,top,580,h);
         region.graphics.endFill();
         addChild(region);
         return region;
      }

      private static function caption(field:TextField, w:int, size:int, align:String="left") : void
      {
         field.mouseEnabled = field.selectable = false;
         field.width = w;
         field.height = size + 10;
         var format:TextFormat = field.defaultTextFormat;
         format.align = align;
         format.size = size;
         field.defaultTextFormat = format;
         field.setTextFormat(format);
      }

      private function entry(control:TextInput, limit:int) : void
      {
         control.actAsButton = true;
         control.maxChars = limit;
         control.textSize = 17;
         control.textField.addEventListener(Event.CHANGE,clearNotice);
      }

      override public function setState(state:uint) : void
      {
         super.setState(state);
         var reserve:Boolean = state == ClanState.RESERVE;
         var founder:Boolean = state == ClanState.REGISTRATION;
         lockArea.visible = false;
         lowerEdge.visible = reserve;
         if(upperMask) upperMask.visible = reserve;
         sheet.mask = reserve ? upperMask : null;
         btnAccept.visible = btnCancel.visible = founder;
         searchComponent.visible = btnInvitePlayer.visible = founder;
         roster.visible = clanInvitesList.visible = textFieldStatus.visible = !reserve;
         textFieldAbbreviationInfo.visible = reserve;
         textInputClanName.alpha = textInputClanAbbreviation.alpha = 1;
         clanInvitesList.alpha = 1;
         clearNotice();
      }

      private function clearNotice(e:Event = null) : void
      {
         notice.text = "";
         btnReserveClanName.y = 142;
      }

      override protected function showClanWarning(container:MovieClip, message:String) : void
      {
         if(!btnReserveClanName.visible) return;
         btnReserveClanName.y = 129;
         notice.text = message;
      }

      override protected function showRegistrationCost(progress:uint, cost:uint) : void
      {
         var paid:String = Util.getMoneyString(progress).slice(0,-1);
         textFieldCostValue.text = paid + " / " + Util.getMoneyString(cost).slice(0,-1);
         textFieldCostValue.setTextFormat(new TextFormat(null,null,0xf2c67d),0,paid.length);
      }
   }
}
