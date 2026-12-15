package survarium.shop
{
   import flash.display.MovieClip;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import scaleform.clik.events.DragEvent;
   import survarium.controls.GangShop;
   import survarium.controls.InventoryItemRenderer;
   
   public class ShopItem extends InventoryItemRenderer
   {
      
      public var _mc2:MovieClip;
      
      public var _mc3:*;
      
      public var textPrice:TextField;
      
      public function ShopItem()
      {
         super();
      }
      
      override protected function initialize() : void
      {
         super.initialize();
         tabEnabled = true;
         descriptor = 200;
         setChildIndex(lock,0);
      }
      
      override public function handleDragEndEvent(param1:DragEvent, param2:Boolean) : void
      {
         var _loc3_:uint = 0;
         var _loc4_:uint = 0;
         var _loc5_:uint = 0;
         var _loc6_:uint = 0;
         var _loc7_:int = 0;
         super.handleDragEndEvent(param1,param2);
         if(param1.dropTarget is SrvInventoryItem)
         {
            _loc3_ = uint(_data.id);
            _loc4_ = 0;
            _loc5_ = uint(_data.dictId);
            _loc6_ = 100;
            _loc7_ = int(_data.count);
            if(_data.is_stack)
            {
               _loc7_ = -1;
            }
            GangShop.buyFunction(0,param1.dragData.id,param1.dragData.dictId,param1.dragTarget.descriptor,100,_loc7_,_data.cost);
         }
      }
      
      public function onBuyDown(param1:*) : void
      {
         param1.stopPropagation();
      }
      
      public function onBuyButton(param1:*) : void
      {
         var _loc2_:uint = uint(_data.id);
         var _loc3_:uint = 0;
         var _loc4_:uint = uint(_data.dictId);
         var _loc5_:uint = 100;
         var _loc6_:int = int(_data.count);
         if(_data.is_stack)
         {
            _loc6_ = -1;
         }
         GangShop.buyFunction(0,1,_loc4_,200,100,_loc6_,_data.cost);
         param1.stopPropagation();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         lock.visible = false;
         if(btn_buy)
         {
            btn_buy.tipData = {"name":"Купить предмет"};
            btn_buy.addEventListener(MouseEvent.MOUSE_DOWN,this.onBuyDown,false,0,true);
            btn_buy.addEventListener(MouseEvent.CLICK,this.onBuyButton,false,0,true);
         }
         mouseChildren = true;
         buttonMode = true;
      }
      
      override protected function updateText() : void
      {
         super.updateText();
         if(Boolean(this.textPrice) && Boolean(_data))
         {
            state_icon.gotoAndStop(1);
            state_icon.mouseEnabled = false;
            this.textPrice.mouseEnabled = false;
            trace("updateTextGangShop",_data.is_stack,_data.clip_size);
            if(Boolean(_data.is_stack) && Boolean(_data.clip_size))
            {
               this.textPrice.text = String(_data.price);
            }
            else
            {
               this.textPrice.text = _data.price;
            }
            state_icon.x = this.textPrice.getLineMetrics(0).x + this.textPrice.x - state_icon.width - 3;
         }
         if(_data)
         {
            if(_data.canBuy)
            {
               lock.visible = false;
               dragEnabled = true;
            }
            else if(dragEnabled)
            {
               lock.visible = true;
               dragEnabled = false;
            }
         }
         else
         {
            lock.visible = false;
         }
      }
   }
}

