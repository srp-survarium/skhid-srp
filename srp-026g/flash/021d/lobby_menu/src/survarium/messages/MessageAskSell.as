package survarium.messages
{
   import flash.external.ExternalInterface;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   
   public class MessageAskSell extends MessageAsk
   {
      
      public function MessageAskSell()
      {
         super();
      }
      
      override protected function onSliderUpdate(param1:IndexEvent = null) : void
      {
         var _loc2_:Number = Math.min(slider.value,_data.count);
         if(_loc2_ > slider.maximum)
         {
            _loc2_ = slider.maximum;
         }
         var _loc3_:int = _loc2_;
         var _loc4_:int = _loc3_ / _step * _price;
         trace("onSliderUpdate",_loc4_,_step,_loc2_,_price);
         _CountPrice.text = String(int(_loc4_));
         var _loc5_:String = "";
         if(_loc2_ - _loc3_ > 0)
         {
            _loc5_ = " + " + int(_loc2_ * _step - _loc3_ * _step) + LocalizationData.getName("item_piece_postfix");
         }
         if(_step > 1)
         {
            _CountLabel.text = "x" + _step.toString();
            _CountLabel2.text = _loc5_;
         }
         else
         {
            _CountLabel.text = _loc3_.toString() + LocalizationData.getName("item_piece_postfix");
         }
         if(_loc2_ == 0)
         {
            yesBtn.enabled = false;
         }
         else
         {
            yesBtn.enabled = true;
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         LocalizationData.addButton(yesBtn,"accept");
         LocalizationData.addTextField(_windowLabel,"sell");
         _CountLabel2.visible = false;
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         var _loc2_:Number = Math.min(slider.value,_data.count);
         if(_loc2_ > slider.maximum)
         {
            _loc2_ = slider.maximum;
         }
         if(slider.visible)
         {
            _data.count = Math.ceil(_loc2_ / _step);
         }
         else
         {
            _data.count = 1;
         }
         Message.onClick(_id,"yes",_data);
         trace("relocate_ok_clicked",_data.id,_data.count,_step,uint(_data.count));
         ExternalInterface.call("sell_ok_clicked",_data.id,uint(_data.count));
         parent.removeChild(this);
      }
   }
}

